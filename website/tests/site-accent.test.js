import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'

class AccentContrast {
  static css = ['../client/shared/styles/site.css', '../client/components/site/layout/tac.css'].map((file) => readFileSync(new URL(file, import.meta.url), 'utf8')).join('\n')
  static WHITE = '#ffffff'
  static NIGHT = '#07090d'
  static AA_TEXT = 4.5
  static AA_LARGE = 3

  /** @param {string} selector @returns {string} */
  static block(selector) {
    const start = AccentContrast.css.indexOf(`${selector} {`)
    return AccentContrast.css.slice(start, AccentContrast.css.indexOf('}', start))
  }

  /** @param {string} selector @param {string} name @returns {string} */
  static value(selector, name) {
    return AccentContrast.block(selector).match(new RegExp(`${name}: (#[0-9a-f]{6})`))[1]
  }

  /** @param {string} name @param {number} side @returns {string} */
  static kyckr(name, side) {
    return AccentContrast.block('[data-site="kyckr"]').match(new RegExp(`${name}: light-dark\\((#[0-9a-f]{6}), (#[0-9a-f]{6})\\)`))[side]
  }

  /** @param {string} hex @returns {number} */
  static luminance(hex) {
    const channels = [1, 3, 5].map((index) => parseInt(hex.slice(index, index + 2), 16) / 255)
    const linear = channels.map((channel) => (channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4))
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
  }

  /** @param {string} first @param {string} second @returns {number} */
  static ratio(first, second) {
    const [light, dark] = [AccentContrast.luminance(first), AccentContrast.luminance(second)].sort((a, b) => b - a)
    return (light + 0.05) / (dark + 0.05)
  }
}

describe('site accents meet WCAG AA', () => {
  const LIGHT = 1
  const DARK = 2
  const kwyckrLight = ':root[w-theme="light"],\n:root[w-theme="auto"]'
  const kwyckrDark = ':root[w-theme="dark"]'

  test('kyckr light accent and primary text', () => {
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-primary', LIGHT), AccentContrast.WHITE)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--site-to', LIGHT), AccentContrast.WHITE)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-on-primary', LIGHT), AccentContrast.kyckr('--w-primary', LIGHT))).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-selected-text', LIGHT), AccentContrast.WHITE)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
  })

  test('kyckr dark accent and primary text', () => {
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-primary', DARK), AccentContrast.NIGHT)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--site-to', DARK), AccentContrast.NIGHT)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-on-primary', DARK), AccentContrast.kyckr('--w-primary', DARK))).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.kyckr('--w-selected-text', DARK), AccentContrast.NIGHT)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
  })

  test('kwyckr light accent and primary text', () => {
    expect(AccentContrast.ratio(AccentContrast.value(kwyckrLight, '--w-primary'), AccentContrast.WHITE)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.value(kwyckrLight, '--site-to'), AccentContrast.WHITE)).toBeGreaterThanOrEqual(AccentContrast.AA_LARGE)
  })

  test('kwyckr dark accent and primary text', () => {
    expect(AccentContrast.ratio(AccentContrast.value(kwyckrDark, '--w-primary'), AccentContrast.NIGHT)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.value(kwyckrDark, '--w-on-primary'), AccentContrast.value(kwyckrDark, '--w-primary'))).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
    expect(AccentContrast.ratio(AccentContrast.value(kwyckrDark, '--w-selected-text'), AccentContrast.NIGHT)).toBeGreaterThanOrEqual(AccentContrast.AA_TEXT)
  })
})
