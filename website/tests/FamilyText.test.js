import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

class FamilyText {
  static client = fileURLToPath(new URL('../client', import.meta.url))
  static DATA_FILE = 'shared/data/family.json'
  static FOOTER_FILE = 'components/site/footer/tac.html'
  static TITLE = 'One family of tools'
  static FOOTER_LINE = '>MIT licensed. Part of one family of tools.</p>'
  static FIELDS = ['title', 'summary', 'tools']

  /** @param {string} file @returns {string} */
  static read(file) {
    return readFileSync(path.join(FamilyText.client, file), 'utf8')
  }
}

describe('the family texts name only the tools', () => {
  test('the family data holds the title, the summary and the tools', () => {
    const family = JSON.parse(FamilyText.read(FamilyText.DATA_FILE))
    expect(Object.keys(family)).toEqual(FamilyText.FIELDS)
    expect(family.title).toBe(FamilyText.TITLE)
  })

  test('the footer line names no company', () => {
    expect(FamilyText.read(FamilyText.FOOTER_FILE)).toContain(FamilyText.FOOTER_LINE)
  })
})
