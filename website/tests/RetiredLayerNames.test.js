import { describe, expect, test } from 'bun:test'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SiteArtifacts } from '../../scripts/site-artifacts.mjs'

class RetiredLayerNames {
  static website = fileURLToPath(new URL('..', import.meta.url))
  static PATTERN = /\b(?:Tac|TAC|Yon|YON)\b/
  static CODE_NAMES = [
    /\bwindow\.Tac\b/g,
    /\bYon(?:\.|::)[Rr]elay\b/g,
    /\bYon (?:JavaScript runtime 'node'|Groovy compiler 'groovyc'|C# runtime 'dotnet'|C\+\+ compiler 'clang\+\+')/g,
  ]
  static TOOL_SENTENCE = '<noscript>Tac requires JavaScript to render this view.</noscript>'
  static TOOL_FOLDER = '.tachyon'
  static COMPRESSED = ['.br', '.gz']

  /** @param {string} folder @returns {string[]} */
  static files(folder) {
    return readdirSync(folder).flatMap((name) => RetiredLayerNames._entry(path.join(folder, name)))
  }

  /** @param {string} entry @returns {string[]} */
  static _entry(entry) {
    return statSync(entry).isDirectory() ? RetiredLayerNames.files(entry) : [entry]
  }

  /** @param {string} text @returns {string} */
  static withoutCodeNames(text) {
    return RetiredLayerNames.CODE_NAMES.reduce((rest, name) => rest.replace(name, ''), text)
  }

  /** @param {string} file @returns {boolean} */
  static names(file) {
    return RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames(readFileSync(file, 'latin1')))
  }

  /** @param {string} folder @returns {string[]} */
  static hits(folder) {
    return RetiredLayerNames.files(folder)
      .filter((file) => RetiredLayerNames.names(file))
      .map((file) => path.relative(folder, file))
  }

  /** @param {string} file @returns {boolean} */
  static writtenBySite(file) {
    return !file.startsWith(RetiredLayerNames.TOOL_FOLDER) && !RetiredLayerNames.COMPRESSED.includes(path.extname(file))
  }

  /** @param {string} built @returns {string[]} */
  static builtHits(built) {
    return RetiredLayerNames.files(built)
      .filter((file) => RetiredLayerNames.writtenBySite(path.relative(built, file)))
      .filter((file) => RetiredLayerNames.builtNames(file))
      .map((file) => path.relative(built, file))
  }

  /** @param {string} file @returns {boolean} */
  static builtNames(file) {
    const text = readFileSync(file, 'latin1').replace(RetiredLayerNames.TOOL_SENTENCE, '')
    return RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames(text))
  }
}

describe('the site calls its two halves the client and the server', () => {
  test('no page source, example or recorded run holds a retired layer name', () => {
    expect(RetiredLayerNames.hits(path.join(RetiredLayerNames.website, 'content'))).toEqual([])
    expect(RetiredLayerNames.hits(path.join(RetiredLayerNames.website, 'runs'))).toEqual([])
  })

  test('no file that the site itself puts into the built site shows a retired layer name', () => {
    const built = SiteArtifacts.web(RetiredLayerNames.website)
    expect(RetiredLayerNames.files(built).length).toBeGreaterThan(0)
    expect(RetiredLayerNames.builtHits(built)).toEqual([])
  })

  test('a name the server tool still requires is allowed, and prose is not', () => {
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('return Yon.relay(command, exchange)'))).toBe(false)
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames("Required Yon C# runtime 'dotnet' was not found."))).toBe(false)
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('a Yon route'))).toBe(true)
    expect(RetiredLayerNames.PATTERN.test(RetiredLayerNames.withoutCodeNames('Caching: Tac'))).toBe(true)
  })
})
