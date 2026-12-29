import { beforeAll, describe, expect, test } from 'bun:test'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SiteArtifacts } from '../../scripts/site-artifacts.mjs'
import { SourceTexts } from '../scripts/source-texts.mjs'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

TestTimeLimit.followTestProfile()

class RetiredLayerNames {
  static website = fileURLToPath(new URL('..', import.meta.url))
  static PATTERN = /\b(?:Tac|TAC|Yon|YON)\b/
  static CODE_NAMES = [
    /\bwindow\.Tac\b/g,
    /\bYon(?:\.|::)[Rr]elay\b/g,
  ]
  static TOOL_SENTENCE = '<noscript>Tac requires JavaScript to render this view.</noscript>'
  static TOOL_FOLDER = '.tachyon'
  static COMPRESSED = ['.br', '.gz']

  static SOURCE_FOLDERS = ['content', 'runs']
  /** @type {Map<string, string>[]} */
  static sources = []
  /** @type {Map<string, string>} */
  static published = new Map()

  static async loadSources() {
    const folders = RetiredLayerNames.SOURCE_FOLDERS.map((folder) => path.join(RetiredLayerNames.website, folder))
    RetiredLayerNames.sources = await Promise.all(folders.map((folder) => RetiredLayerNames.texts(folder)))
  }

  static async loadPublished() {
    RetiredLayerNames.published = await RetiredLayerNames.texts(SiteArtifacts.web(RetiredLayerNames.website))
  }

  /** @param {string} folder @returns {Promise<Map<string, string>>} */
  static async texts(folder) {
    const files = await SourceTexts.filesIn(folder)
    const texts = await SourceTexts.ofFiles(files, 'latin1')
    return new Map([...texts].map(([file, text]) => [path.relative(folder, file), text]))
  }

  /** @param {string} text @returns {string} */
  static withoutCodeNames(text) {
    return RetiredLayerNames.CODE_NAMES.reduce((rest, name) => rest.replace(name, ''), text)
  }

  /** @param {string} text @returns {boolean} */
  static names(text) {
    return RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames(text))
  }

  /** @param {Map<string, string>} texts @returns {string[]} */
  static hits(texts) {
    return [...texts].filter(([, text]) => RetiredLayerNames.names(text)).map(([file]) => file)
  }

  /** @param {string} file @returns {boolean} */
  static writtenBySite(file) {
    return !file.startsWith(RetiredLayerNames.TOOL_FOLDER) && !RetiredLayerNames.COMPRESSED.includes(path.extname(file))
  }

  /** @param {Map<string, string>} built @returns {string[]} */
  static builtHits(built) {
    return [...built]
      .filter(([file]) => RetiredLayerNames.writtenBySite(file))
      .filter(([, text]) => RetiredLayerNames.names(text.replace(RetiredLayerNames.TOOL_SENTENCE, '')))
      .map(([file]) => file)
  }
}

describe('the site calls its two halves the client and the server', () => {
  beforeAll(RetiredLayerNames.loadSources, TestTimeLimit.READING_MILLISECONDS)

  test('no page source, example or recorded run holds a retired layer name', () => {
    expect(RetiredLayerNames.sources.map((texts) => texts.size > 0)).toEqual([true, true])
    expect(RetiredLayerNames.sources.flatMap((texts) => RetiredLayerNames.hits(texts))).toEqual([])
  })

  test('a name the server tool still requires is allowed, and prose is not', () => {
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('return Yon.relay(command, exchange)'))).toBe(false)
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('a Yon route'))).toBe(true)
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('Caching: Tac'))).toBe(true)
  })
})

describe('the built site calls its two halves the client and the server', () => {
  beforeAll(RetiredLayerNames.loadPublished, TestTimeLimit.READING_MILLISECONDS)

  test('no file that the site itself puts into the built site shows a retired layer name', () => {
    expect(RetiredLayerNames.published.size).toBeGreaterThan(0)
    expect(RetiredLayerNames.builtHits(RetiredLayerNames.published)).toEqual([])
  })
})
