import { setDefaultTimeout } from 'bun:test'
import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

export class TestTimeLimit {
  static BASE_MILLISECONDS = 5_000
  static DEFAULT_SCALE = 1
  static READING_MILLISECONDS = 600_000
  static PROFILES = ['application.test.json', 'application.test.local.json']
  static repository = fileURLToPath(new URL('../../..', import.meta.url))

  static followTestProfile() {
    setDefaultTimeout(TestTimeLimit.milliseconds(TestTimeLimit.repository))
  }

  /**
   * @param {string} folder
   * @returns {number}
   */
  static milliseconds(folder) {
    const scales = TestTimeLimit.PROFILES.map(name => TestTimeLimit.scaleIn(path.join(folder, name)))
    return TestTimeLimit.BASE_MILLISECONDS * (scales.findLast(scale => scale !== undefined) ?? TestTimeLimit.DEFAULT_SCALE)
  }

  /**
   * @param {string} file
   * @returns {number | undefined}
   */
  static scaleIn(file) {
    if (!existsSync(file)) return undefined
    return JSON.parse(readFileSync(file, 'utf8')).test?.timeScale
  }
}
