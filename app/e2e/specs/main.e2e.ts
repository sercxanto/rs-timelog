import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { $, browser, expect } from '@wdio/globals'
import { application, LOG_FILE_VARIABLE, timestamp } from '../sandbox.ts'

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

    const reports = $('button=Reports…')
    await reports.click()
    const dialog = $('dialog')
    await expect(dialog).toBeDisplayed()
    const preview = dialog.$('textarea[aria-label="Report preview"]')
    await expect(preview).toHaveValue(expect.stringMatching(/^Projekt Alpha: Workshop +45 min$/m))
    await expect(preview).toHaveValue(expect.stringMatching(/^Mail +30 min$/m))
    await dialog.$('button=Close').click()
    await expect($('dialog[open]')).not.toExist()
    await expect(reports).toBeFocused()

    await $('button=Clear search').click()
    await selection('View').selectByAttribute('value', 'chronological')
    await selection('Period').selectByAttribute('value', 'day')
    await $('button=Today').click()
    await expect(entryField()).toBeDisplayed()
    await expect(entries()).toHaveText(expect.stringContaining('from outside'))
    await expect(entries().$$('tr')).toBeElementsArrayOfSize(entryLines().length)
  })

  it('a_second_start_brings_back_the_first_window', async () => {
    const second = spawnSync(application, [], { timeout: 15_000, encoding: 'utf8' })
    if (second.status !== 0) console.error(second.stderr)
    expect(second.error).toBeUndefined()
    expect(second.status).toBe(0)
    expect(await browser.getTitle()).toBe('rs-timelog')
  })
})
