import { beforeAll, describe, expect, test } from 'bun:test'
import { existsSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SiteArtifacts } from '../../scripts/site-artifacts.mjs'
import { SourceTexts } from '../scripts/source-texts.mjs'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

TestTimeLimit.followTestProfile()

class OtherToolNames {
  static website = fileURLToPath(new URL('..', import.meta.url))
  static PATTERN = /kwyckr|kw\.yckr\.dev/i
  static TEXT_FILES = /\.(html|css|js|mjs|json|txt|svg|xml|webmanifest|md)$/
  static SKIPPED_FOLDERS = new Set(['tests', 'node_modules'])
  /** @type {Map<string, string>} */
  static served = new Map()
  /** @type {Map<string, string>} */
  static published = new Map()

  static async loadServed() {
    OtherToolNames.served = await OtherToolNames.texts(path.join(OtherToolNames.website, 'client'))
  }

  static async loadPublished() {
    OtherToolNames.published = await OtherToolNames.texts(OtherToolNames.built())
  }

  /** @param {string} folder @returns {Promise<Map<string, string>>} */
  static async texts(folder) {
    const files = await SourceTexts.filesIn(folder)
    return SourceTexts.ofFiles(files.filter((file) => OtherToolNames.isChecked(path.relative(folder, file))))
  }

  /** @param {string} file @returns {boolean} */
  static isChecked(file) {
    const folders = path.dirname(file).split(path.sep)
    return OtherToolNames.TEXT_FILES.test(file) && !folders.some((folder) => OtherToolNames.SKIPPED_FOLDERS.has(folder))
  }

  /** @param {Map<string, string>} texts @returns {string[]} */
  static hits(texts) {
    return [...texts].filter(([, text]) => OtherToolNames.PATTERN.test(text)).map(([file]) => file)
  }

  /** @returns {string} */
  static built() {
    return SiteArtifacts.web(OtherToolNames.website)
  }
}

describe('the KYCKR site never names the frontend tool', () => {
  beforeAll(OtherToolNames.loadServed, TestTimeLimit.READING_MILLISECONDS)

  test('the served sources hold no other tool name or host', () => {
    expect(OtherToolNames.served.size).toBeGreaterThan(0)
    expect(OtherToolNames.hits(OtherToolNames.served)).toEqual([])
  })

  test('the pattern finds the name and the host in any letter case but not the own name', () => {
    expect(OtherToolNames.PATTERN.test('see KWYCKR')).toBe(true)
    expect(OtherToolNames.PATTERN.test('see kwyckr')).toBe(true)
    expect(OtherToolNames.PATTERN.test('https://KW.yckr.dev')).toBe(true)
    expect(OtherToolNames.PATTERN.test('KYCKR at k.yckr.dev')).toBe(false)
  })
})

describe('the built KYCKR site never names the frontend tool', () => {
  beforeAll(OtherToolNames.loadPublished, TestTimeLimit.READING_MILLISECONDS)

  test('the built site exists and holds no other tool name or host', () => {
    expect(existsSync(OtherToolNames.built())).toBe(true)
    expect(OtherToolNames.hits(OtherToolNames.published)).toEqual([])
  })
})
