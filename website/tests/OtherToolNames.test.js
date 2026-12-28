import { describe, expect, test } from 'bun:test'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SiteArtifacts } from '../../scripts/site-artifacts.mjs'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

TestTimeLimit.followTestProfile()

class OtherToolNames {
  static website = fileURLToPath(new URL('..', import.meta.url))
  static PATTERN = /kwyckr|kw\.yckr\.dev/i
  static TEXT_FILES = /\.(html|css|js|mjs|json|txt|svg|xml|webmanifest|md)$/
  static SKIPPED_FOLDERS = new Set(['tests', 'node_modules'])

  /** @param {string} folder @returns {string[]} */
  static files(folder) {
    return readdirSync(folder).flatMap((name) => OtherToolNames._entry(path.join(folder, name)))
  }

  /** @param {string} entry @returns {string[]} */
  static _entry(entry) {
    if (statSync(entry).isDirectory()) return OtherToolNames._folder(entry)
    return OtherToolNames.TEXT_FILES.test(entry) ? [entry] : []
  }

  /** @param {string} folder @returns {string[]} */
  static _folder(folder) {
    if (OtherToolNames.SKIPPED_FOLDERS.has(path.basename(folder))) return []
    return OtherToolNames.files(folder)
  }

  /** @param {string} folder @returns {string[]} */
  static hits(folder) {
    return OtherToolNames.files(folder).filter((file) => OtherToolNames.PATTERN.test(readFileSync(file, 'utf8')))
  }

  /** @returns {string} */
  static built() {
    return SiteArtifacts.web(OtherToolNames.website)
  }
}

describe('the KYCKR site never names the frontend tool', () => {
  test('the served sources hold no other tool name or host', () => {
    expect(OtherToolNames.hits(path.join(OtherToolNames.website, 'client'))).toEqual([])
  })

  test('the built site exists and holds no other tool name or host', () => {
    expect(existsSync(OtherToolNames.built())).toBe(true)
    expect(OtherToolNames.hits(OtherToolNames.built())).toEqual([])
  })

  test('the pattern finds the name and the host in any letter case but not the own name', () => {
    expect(OtherToolNames.PATTERN.test('see KWYCKR')).toBe(true)
    expect(OtherToolNames.PATTERN.test('see kwyckr')).toBe(true)
    expect(OtherToolNames.PATTERN.test('https://KW.yckr.dev')).toBe(true)
    expect(OtherToolNames.PATTERN.test('KYCKR at k.yckr.dev')).toBe(false)
  })
})
