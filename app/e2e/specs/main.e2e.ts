import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { Key } from 'webdriverio'
import { $, browser, expect } from '@wdio/globals'
import {
  ALTERNATE_LOG_VARIABLE,
  application,
  LOG_FILE_VARIABLE,
  SETTINGS_FILE_VARIABLE,
  timestamp,
} from '../sandbox.ts'

// The tests run one after the other against the same app and log file.

/** The log file the sandbox has made for this spec file. */
function logFile(): string {
  const file = process.env[LOG_FILE_VARIABLE]
  if (!file) throw new Error(`${LOG_FILE_VARIABLE} is not set.`)
  return file
}

/** The lines of the log file which are not blank, all of them entries of today. */
function entryLines(): string[] {
  const today =
    fs
      .readFileSync(logFile(), 'utf8')
      .split(/\r?\n\r?\n/)
      .at(-1) ?? ''
  return today.split(/\r?\n/).filter((line) => line.trim() !== '')
}

/** The last line of the log file which is not blank. */
function lastLine(): string {
  return entryLines().at(-1) ?? ''
}

const entryField = () => $('[role="combobox"][aria-label="New entry"]')
const entries = () => $('table[aria-label="Entries"]')
const menuButton = (label = 'Menu') => $(`button[aria-label="${label}"]`)
const selection = (label: string) => $(`//label[normalize-space(text())="${label}"]/select`)

/**
 * Waits until the last line of the log file ends with `end`, and the table shows
 * every line. Only then is the field ready for the next entry: it ignores Enter
 * while an entry is being added.
 */
async function waitForAdded(end: string): Promise<void> {
  await browser.waitUntil(() => lastLine().endsWith(end), {
    timeout: 5000,
    timeoutMsg: `The last line of the log file does not end with '${end}': ${lastLine()}`,
  })
  await expect(entries().$$('tr')).toBeElementsArrayOfSize(entryLines().length)
}
const suggestions = () => $('[role="listbox"][aria-label="Suggestions"]')

// WebKit can lose the element handle while React removes the dialog after Save.
// Return only the result of the check from the webview.
async function waitForDialogToClose(): Promise<void> {
  await browser.waitUntil(
    () => browser.execute("return document.querySelector('dialog[open]') === null"),
    {
      timeoutMsg: 'The dialog is still open.',
    },
  )
}

/** Opens the menu of the header bar and chooses `item`. */
async function chooseFromMenu(item: string, label = 'Menu'): Promise<void> {
  await menuButton(label).click()
  // By its name: the text of an item also holds its shortcut.
  await $(`[role="menuitem"][aria-label="${item}"]`).click()
}

describe('rs-timelog', () => {
  // Unless the app shows the log file of the sandbox, no test runs, and none adds
  // an entry to another file.
  before(async () => {
    await expect(entries().$$('tr')).toBeElementsArrayOfSize(entryLines().length)
    await expect(entries()).toHaveText(expect.stringContaining('arrived'))
    await expect(entries()).toHaveText(expect.stringContaining('Projekt Alpha: Review'))
  })

  it('shows_the_entries_of_today', async () => {
    await expect(entries()).toHaveText(expect.stringContaining('Projekt Alpha: Review'))
  })

  it('navigates while typing', async () => {
    const heading = await $('h1').getText()
    const originalLog = fs.readFileSync(logFile())
    await entryField().setValue('Review')
    for (const key of [Key.ArrowLeft, Key.ArrowRight, Key.ArrowLeft, Key.Home]) {
      await browser.keys([Key.Alt, key])
      if (key === Key.ArrowLeft) await expect($('h1')).not.toHaveText(heading)
      else await expect($('h1')).toHaveText(heading)
      await expect(entryField()).toBeFocused()
      await expect(entryField()).toHaveValue('Review')
    }
    expect(fs.readFileSync(logFile())).toEqual(originalLog)
    await entryField().clearValue()
  })

  // Before the tests that add entries now: a correction to a time before the
  // latest entry is not applied.
  it('corrects_the_time', async () => {
    const before = Date.now()
    await entryField().setValue('-5 e2e corrected')
    await browser.keys('Enter')
    await waitForAdded(': e2e corrected')
    const after = Date.now()
    const line = lastLine()
    const match = /^(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d): (.*)$/.exec(line)
    if (!match) throw new Error(`Not an entry: ${line}`)
    const [year, month, day, hour, minute] = match.slice(1, 6).map(Number)
    const written = new Date(year, month - 1, day, hour, minute).getTime()
    // The app drops the seconds, so the time lies up to a minute before.
    const fiveMinutes = 5 * 60_000
    expect(written).toBeGreaterThan(before - fiveMinutes - 60_000)
    expect(written).toBeLessThanOrEqual(after - fiveMinutes)
    expect(match[6]).toBe('e2e corrected')
  })

  it('adds_an_entry_on_enter', async () => {
    await entryField().setValue('e2e: added')
    await browser.keys('Enter')
    await waitForAdded(': e2e: added')
    await expect(entries()).toHaveText(expect.stringContaining('e2e: added'))
  })

  it('completes_an_earlier_entry', async () => {
    await entryField().setValue('pa rev')
    await expect(suggestions().$('[role="option"]=Projekt Alpha: Review')).toBeDisplayed()
    // Down highlights the suggestion, Enter takes it, and the next Enter adds it.
    await browser.keys('ArrowDown')
    await browser.keys('Enter')
    await browser.keys('Enter')
    await waitForAdded(': Projekt Alpha: Review')
  })

  it('reads_the_file_again_after_an_outside_change', async () => {
    const content = fs.readFileSync(logFile(), 'utf8')
    const separator = content === '' || content.endsWith('\n') ? '' : '\n'
    fs.appendFileSync(logFile(), `${separator}${timestamp(new Date())}: from outside\n`)
    await expect(entries()).toHaveText(expect.stringContaining('from outside'), { wait: 5000 })
  })

  it('searches_a_grouped_week_and_previews_its_report', async () => {
    await selection('Period').selectByAttribute('value', 'week')
    const previousWeek = $('button[aria-label="Previous week"]')
    await expect(previousWeek).toBeEnabled()
    await previousWeek.click()
    await selection('View').selectByAttribute('value', 'grouped')
    await expect(entries()).toHaveText(expect.stringContaining('Mail'))
    await $('input[type="search"]').setValue('Projekt Alpha')

    const rows = entries().$$('tr')
    await expect(rows).toBeElementsArrayOfSize(1)
    await expect(rows[0].$('.entry-text')).toHaveText('Projekt Alpha: Workshop')
    await expect(rows[0].$('.entry-duration')).toHaveText('0:45')

    await chooseFromMenu('Reports…')
    const dialog = $('dialog')
    await expect(dialog).toBeDisplayed()
    const preview = dialog.$('textarea[aria-label="Report preview"]')
    await expect(preview).toHaveValue(expect.stringMatching(/^Projekt Alpha: Workshop +45 min$/m))
    await expect(preview).toHaveValue(expect.stringMatching(/^Mail +30 min$/m))
    await dialog.$('button=Close').click()
    await waitForDialogToClose()
    await expect(menuButton()).toBeFocused()

    await $('button=Clear search').click()
    await selection('View').selectByAttribute('value', 'chronological')
    await selection('Period').selectByAttribute('value', 'day')
    await $('button[aria-label="Today"]').click()
    await expect(entryField()).toBeDisplayed()
    await expect(entries()).toHaveText(expect.stringContaining('from outside'))
    await expect(entries().$$('tr')).toBeElementsArrayOfSize(entryLines().length)
  })

  it('keeps_the_header_on_one_row_in_a_narrow_window', async () => {
    const original = await browser.getWindowRect()
    try {
      await browser.setWindowRect(null, null, 420, original.height)
      const labels = ['Previous day', 'Today', 'Next day', 'Menu']
      const rows = new Set<number>()
      for (const label of labels) {
        const button = $(`button[aria-label="${label}"]`)
        await expect(button).toBeDisplayed()
        rows.add((await button.getLocation()).y)
      }
      expect([...rows]).toHaveLength(1)
      // Today is the current virtual day, so there is nothing to go forward to.
      await expect($('button[aria-label="Next day"]')).toBeDisabled()
    } finally {
      await browser.setWindowRect(null, null, original.width, original.height)
    }
  })

  it('a_second_start_brings_back_the_first_window', async () => {
    const second = spawnSync(application, [], { timeout: 15_000, encoding: 'utf8' })
    if (second.status !== 0) console.error(second.stderr)
    expect(second.error).toBeUndefined()
    expect(second.status).toBe(0)
    expect(await browser.getTitle()).toBe('rs-timelog')
  })
  it('recovers from invalid settings without losing the entry draft or touching either log', async () => {
    const settings = process.env[SETTINGS_FILE_VARIABLE]
    const alternate = process.env[ALTERNATE_LOG_VARIABLE]
    if (!settings || !alternate) throw new Error('The sandbox paths are missing.')
    const originalSettings = fs.readFileSync(settings)
    const originalLog = fs.readFileSync(logFile())
    const originalAlternate = fs.readFileSync(alternate)

    await entryField().setValue('Review')
    try {
      fs.writeFileSync(settings, Buffer.concat([originalSettings, Buffer.from('hours = 25\n')]))
      await chooseFromMenu('Settings…')
      await expect($('button=Open settings file')).toBeDisplayed()
      await expect($('button=Retry')).toBeDisplayed()
      await expect($('button=Quit')).toBeDisplayed()
      await expect(entries()).not.toExist()
      await expect(entryField()).not.toExist()
    } finally {
      fs.writeFileSync(settings, originalSettings)
    }
    await $('button=Retry').click()
    await expect(entries()).toBeDisplayed()
    await expect(entryField()).toHaveValue('Review')
    expect(fs.readFileSync(logFile())).toEqual(originalLog)
    expect(fs.readFileSync(alternate)).toEqual(originalAlternate)
    await entryField().clearValue()
  })

  it('switches the log in Settings, localizes reports, and keeps both preferences after restart', async () => {
    const alternate = process.env[ALTERNATE_LOG_VARIABLE]
    if (!alternate) throw new Error(`${ALTERNATE_LOG_VARIABLE} is not set.`)
    const originalA = fs.readFileSync(logFile())
    const originalB = fs.readFileSync(alternate, 'utf8')

    await chooseFromMenu('Settings…')
    const dialog = () => $('dialog[open]')
    await expect(selection('Language')).toHaveValue('en')
    await $('//label[contains(., "Use default log file:")]/input').click()
    await selection('Default view').selectByAttribute('value', 'grouped')
    await dialog().$('button=Save').click()
    await waitForDialogToClose()
    await expect(entries()).toHaveText(expect.stringContaining('Project: Review'))
    await expect(entries()).not.toHaveText(expect.stringContaining('Projekt Alpha'))
    await expect(selection('View')).toHaveValue('grouped')

    await chooseFromMenu('Reports…')
    const english = dialog().$('textarea[aria-label="Report preview"]')
    await expect(english).toHaveValue(expect.stringMatching(/^Daily report/m))
    await expect(english).toHaveValue(expect.stringMatching(/^Total work done: 30 min$/m))
    await expect(english).toHaveValue(expect.stringMatching(/^Time spent slacking: 15 min$/m))
    await expect(english).toHaveValue(expect.stringMatching(/^ {2}team +0:30$/m))
    await dialog().$('button=Close').click()

    await chooseFromMenu('Settings…')
    await selection('Language').selectByAttribute('value', 'de')
    await dialog().$('button=Save').click()
    await waitForDialogToClose()
    const germanEntries = $('table[aria-label="Einträge"]')
    const germanInput = $('[role="combobox"][aria-label="Neuer Eintrag"]')
    await expect(germanEntries).toHaveText(expect.stringContaining('Project: Review'))
    await expect(selection('Ansicht')).toHaveValue('grouped')

    await germanInput.click()
    await germanInput.setValue('rev')
    const germanSuggestions = $('[role="listbox"][aria-label="Vorschläge"]')
    await expect(germanSuggestions.$('[role="option"]=Project: Review -- team')).toBeDisplayed()
    await expect(germanSuggestions.$('[role="option"]=Projekt Alpha: Review')).not.toExist()

    await chooseFromMenu('Berichte…', 'Menü')
    const german = dialog().$('textarea[aria-label="Berichtsvorschau"]')
    await expect(german).toHaveValue(expect.stringMatching(/^Tagesbericht/m))
    await expect(german).toHaveValue(expect.stringMatching(/^Project: Review +30 min$/m))
    await expect(german).toHaveValue(expect.stringMatching(/^Arbeitszeit insgesamt: 30 min$/m))
    await expect(german).toHaveValue(expect.stringMatching(/^Pausenzeit: 15 min$/m))
    await expect(german).toHaveValue(expect.stringMatching(/^ {2}team +0:30$/m))
    await dialog().$('button=Schließen').click()

    await germanInput.click()
    await germanInput.setValue('Only in log B')
    await browser.keys('Enter')
    await expect(germanEntries).toHaveText(expect.stringContaining('Only in log B'))
    const savedB = fs.readFileSync(alternate, 'utf8')
    expect(savedB.startsWith(originalB)).toBe(true)
    expect(savedB.slice(originalB.length)).toMatch(
      /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}: Only in log B\n$/,
    )
    expect(fs.readFileSync(logFile())).toEqual(originalA)

    await browser.reloadSession()
    await expect($('[role="combobox"][aria-label="Neuer Eintrag"]')).toBeDisplayed()
    const restartedEntries = $('table[aria-label="Einträge"]')
    await expect(restartedEntries).toHaveText(expect.stringContaining('Only in log B'))
    await expect(restartedEntries).not.toHaveText(expect.stringContaining('Projekt Alpha'))
    await expect(selection('Ansicht')).toHaveValue('grouped')
  })
})
