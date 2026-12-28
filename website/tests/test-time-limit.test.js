import { afterEach, describe, expect, test } from 'bun:test'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

class ProfileFolder {
  /** @type {string[]} */
  static made = []

  /**
   * @param {Record<string, object>} files
   * @returns {string}
   */
  static with(files) {
    const folder = mkdtempSync(path.join(tmpdir(), 'kyckr-test-profile-'))
    ProfileFolder.made.push(folder)
    for (const [name, value] of Object.entries(files)) writeFileSync(path.join(folder, name), JSON.stringify(value))
    return folder
  }

  static removeAll() {
    for (const folder of ProfileFolder.made.splice(0)) rmSync(folder, { recursive: true, force: true })
  }
}

afterEach(ProfileFolder.removeAll)

describe('the time limit of a site test follows test.timeScale', () => {
  test('without a profile the limit is 5 seconds', () => {
    expect(TestTimeLimit.milliseconds(ProfileFolder.with({}))).toBe(5_000)
  })

  test('the scale of application.test.json makes the limit longer', () => {
    const folder = ProfileFolder.with({ 'application.test.json': { test: { timeScale: 3 } } })
    expect(TestTimeLimit.milliseconds(folder)).toBe(15_000)
  })

  test('the scale of application.test.local.json wins', () => {
    const folder = ProfileFolder.with({
      'application.test.json': { test: { timeScale: 1 } },
      'application.test.local.json': { test: { timeScale: 40 } },
    })
    expect(TestTimeLimit.milliseconds(folder)).toBe(200_000)
  })

  test('a local profile without a scale keeps the scale of the repository', () => {
    const folder = ProfileFolder.with({
      'application.test.json': { test: { timeScale: 2 } },
      'application.test.local.json': { test: { ci: true } },
    })
    expect(TestTimeLimit.milliseconds(folder)).toBe(10_000)
  })
})
