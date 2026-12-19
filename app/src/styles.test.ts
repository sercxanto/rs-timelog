import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const css = readFileSync('src/styles.css', 'utf8')
const darkStart = css.indexOf('@media (prefers-color-scheme: dark)')
const bodyStart = css.indexOf('\nbody {')

function tokens(block: string): Record<string, string> {
  return Object.fromEntries(
    [...block.matchAll(/--([a-z-]+):\s*(#[0-9a-fA-F]{6})/g)].map((match) => [match[1], match[2]]),
  )
}

const light = tokens(css.slice(css.indexOf(':root {'), darkStart))
const themes = { light, dark: { ...light, ...tokens(css.slice(darkStart, bodyStart)) } }

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const channel = parseInt(hex.slice(at, at + 2), 16) / 255
    return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function ratio(first: string, second: string): number {
  const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (high + 0.05) / (low + 0.05)
}

const surfaces = ['background', 'header', 'control', 'field', 'warning', 'error', 'highlight']

describe.each(Object.entries(themes))('colour tokens, %s theme', (_name, theme) => {
  it.each(surfaces)('keeps text at 4.5:1 or more on %s', (surface) => {
    for (const text of ['text', 'muted']) {
      expect(ratio(theme[text], theme[surface]), `${text} on ${surface}`).toBeGreaterThanOrEqual(
        4.5,
      )
    }
  })

  it.each(surfaces)('keeps control borders and focus rings at 3:1 or more on %s', (surface) => {
    for (const token of ['control-border', 'accent']) {
      expect(ratio(theme[token], theme[surface]), `${token} on ${surface}`).toBeGreaterThanOrEqual(
        3,
      )
    }
  })

  it('keeps text on the suggested action and links at 4.5:1 or more', () => {
    for (const fill of ['accent-fill', 'accent-fill-hover']) {
      expect(ratio(theme['accent-text-on-fill'], theme[fill]), fill).toBeGreaterThanOrEqual(4.5)
    }
    for (const surface of ['background', 'header']) {
      expect(
        ratio(theme['accent-text'], theme[surface]),
        `link on ${surface}`,
      ).toBeGreaterThanOrEqual(4.5)
    }
  })
})
