import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { FyloStaging } from './fylo-staging.mjs'
import { RecordedRuns } from './recorded-runs.mjs'
import { SourceTexts } from './source-texts.mjs'

/** @typedef {{ source: string, output: string, escapeNonAscii: boolean, omit?: string[] }} GeneratedFile */

export class SiteContent {
  static website = fileURLToPath(new URL('..', import.meta.url))
  static contentFolder = path.join(SiteContent.website, 'content')
  static listFile = path.join(SiteContent.contentFolder, 'generated-files.json')
  static TEST_UNIT_PATH = /^(server|client)\/tests\/[A-Z]\w*Test\.(js|ts|py|php|java|groovy|kt|cs|fs|rs|swift|dart|go|rb|lua|hpp)$/
  static NEEDS_FYLO = 'fylo'
  static CHECKED_BY_TESTS = 'tests'
  /** @type {Map<string, string>} */
  static sources = new Map()

  static async preload() {
    SiteContent.sources = await SourceTexts.inFolder(SiteContent.contentFolder)
  }

  /** @returns {GeneratedFile[]} */
  static generatedFiles() {
    return JSON.parse(SiteContent.readText(SiteContent.listFile))
  }

  /**
   * @param {string} name
   * @param {boolean} [withSources]
   * @returns {any}
   */
  static data(name, withSources = false) {
    const file = SiteContent.generatedFiles().find(entry => path.basename(entry.output) === name)
    if (!file) throw new Error(`website/content/generated-files.json does not list ${name}`)
    return SiteContent.value(file, withSources)
  }

  /**
   * @param {GeneratedFile} file
   * @param {boolean} [withSources]
   * @returns {any}
   */
  static value(file, withSources = false) {
    const value = SiteContent.load(path.join(SiteContent.contentFolder, file.source), SiteContent.readText, withSources)
    return SiteContent.without(value, file.omit ?? [])
  }

  /**
   * @param {any} value
   * @param {string[]} keys
   * @returns {any}
   */
  static without(value, keys) {
    if (Array.isArray(value)) return value.map(item => SiteContent.without(item, keys))
    if (value === null || typeof value !== 'object') return value
    const kept = Object.entries(value).filter(([key]) => !keys.includes(key))
    return Object.fromEntries(kept.map(([key, item]) => [key, SiteContent.without(item, keys)]))
  }

  /**
   * @param {GeneratedFile} file
   * @returns {string}
   */
  static render(file) {
    const text = `${JSON.stringify(SiteContent.value(file), null, 2)}\n`
    if (!file.escapeNonAscii) return text
    return SiteContent.escapeNonAscii(text)
  }

  /**
   * @param {GeneratedFile} file
   * @returns {string}
   */
  static outputPath(file) {
    return path.join(SiteContent.website, file.output)
  }

  /**
   * @param {string} jsonFile
   * @param {(file: string) => any} [readFile]
   * @param {boolean} [withSources]
   * @returns {any}
   */
  static load(jsonFile, readFile = SiteContent.readText, withSources = false) {
    const value = JSON.parse(SiteContent.readText(jsonFile))
    return SiteContent.resolve(value, path.dirname(jsonFile), readFile, withSources)
  }

  /**
   * @param {any} value
   * @param {string} folder
   * @param {(file: string) => any} [readFile]
   * @param {boolean} [withSources]
   * @returns {any}
   */
  static resolve(value, folder, readFile = SiteContent.readText, withSources = false) {
    if (Array.isArray(value)) return value.map(item => SiteContent.resolve(item, folder, readFile, withSources))
    if (value === null || typeof value !== 'object') return value
    if (SiteContent.isReference(value, 'include')) return SiteContent.load(SiteContent.inside(folder, value.include), readFile, withSources)
    if (SiteContent.isReference(value, 'file')) return readFile(SiteContent.inside(folder, value.file))
    /** @type {Record<string, any>} */
    const result = {}
    for (const [key, item] of Object.entries(value)) result[key] = SiteContent.resolve(item, folder, readFile, withSources)
    return SiteContent.withRecordedOnlyRuns(SiteContent.withRunDetails(result, SiteContent.snippetSource(value, folder), withSources))
  }

  /**
   * @param {Record<string, any>} result
   * @returns {Record<string, any>}
   */
  static withRecordedOnlyRuns(result) {
    const reason = SiteContent.recordedOnlyReason(result.files)
    if (reason === undefined) return result
    /** @type {Record<string, any>[]} */
    const files = result.files
    return { ...result, files: files.map(file => SiteContent.recordedOnly(file, reason)) }
  }

  /**
   * @param {unknown} files
   * @returns {string | undefined}
   */
  static recordedOnlyReason(files) {
    if (!Array.isArray(files)) return undefined
    return SiteContent.reasonFor(SiteContent.textFiles(files))
  }

  /**
   * @param {{name: string, code: string}[]} files
   * @returns {string | undefined}
   */
  static reasonFor(files) {
    if (FyloStaging.isNeeded(files)) return SiteContent.NEEDS_FYLO
    if (files.some(file => SiteContent.TEST_UNIT_PATH.test(file.name))) return SiteContent.CHECKED_BY_TESTS
    return undefined
  }

  /**
   * @param {any[]} files
   * @returns {{name: string, code: string}[]}
   */
  static textFiles(files) {
    return files.filter(file => typeof file?.code === 'string')
  }

  /**
   * @param {Record<string, any>} file
   * @param {string} reason
   * @returns {Record<string, any>}
   */
  static recordedOnly(file, reason) {
    if (file.run === undefined) return file
    return { ...file, recordedOnly: reason }
  }

  /**
   * @param {Record<string, any>} value
   * @param {string} folder
   * @returns {string | undefined}
   */
  static snippetSource(value, folder) {
    if (typeof value.name !== 'string' || !SiteContent.isReference(value.code ?? {}, 'file')) return undefined
    return path.relative(SiteContent.contentFolder, SiteContent.inside(folder, value.code.file)).split(path.sep).join('/')
  }

  /**
   * @param {Record<string, any>} result
   * @param {string | undefined} source
   * @param {boolean} withSources
   * @returns {Record<string, any>}
   */
  static withRunDetails(result, source, withSources) {
    if (source === undefined) return result
    return { ...result, ...SiteContent.runField(result, source), ...SiteContent.sourceField(source, withSources) }
  }

  /**
   * @param {Record<string, any>} file
   * @param {string} source
   * @returns {{ run?: string }}
   */
  static runField(file, source) {
    if (!RecordedRuns.isRecordable(file.name, String(file.code))) return {}
    return { run: RecordedRuns.idFor(source) }
  }

  /**
   * @param {string} source
   * @param {boolean} withSources
   * @returns {{ source?: string }}
   */
  static sourceField(source, withSources) {
    if (!withSources) return {}
    return { source }
  }

  /**
   * @param {string} file
   * @returns {string}
   */
  static readText(file) {
    return SiteContent.sources.get(file) ?? readFileSync(file, 'utf8')
  }

  /**
   * @param {string} jsonFile
   * @returns {string[]}
   */
  static referencedFiles(jsonFile) {
    const files = [jsonFile]
    SiteContent.collectReferences(JSON.parse(SiteContent.readText(jsonFile)), path.dirname(jsonFile), files)
    return files
  }

  /**
   * @param {any} value
   * @param {string} folder
   * @param {string[]} files
   */
  static collectReferences(value, folder, files) {
    if (value === null || typeof value !== 'object') return
    if (SiteContent.isReference(value, 'include')) {
      files.push(...SiteContent.referencedFiles(SiteContent.inside(folder, value.include)))
      return
    }
    if (SiteContent.isReference(value, 'file')) {
      files.push(SiteContent.inside(folder, value.file))
      return
    }
    for (const item of Object.values(value)) SiteContent.collectReferences(item, folder, files)
  }

  /**
   * @param {Record<string, any>} value
   * @param {string} key
   * @returns {boolean}
   */
  static isReference(value, key) {
    const keys = Object.keys(value)
    return keys.length === 1 && keys[0] === key && typeof value[key] === 'string'
  }

  /**
   * @param {string} folder
   * @param {string} relativePath
   * @returns {string}
   */
  static inside(folder, relativePath) {
    const file = path.resolve(folder, relativePath)
    const fromContent = path.relative(SiteContent.contentFolder, file)
    if (path.isAbsolute(relativePath) || fromContent.startsWith('..') || path.isAbsolute(fromContent)) {
      throw new Error(`${relativePath} in ${folder} points outside website/content`)
    }
    return file
  }

  /**
   * @param {string} text
   * @returns {string}
   */
  static escapeNonAscii(text) {
    return text.replace(/[\u007f-\uffff]/g, character => `\\u${character.charCodeAt(0).toString(16).padStart(4, '0')}`)
  }
}
