import { beforeAll, describe, expect, test } from 'bun:test'
import path from 'node:path'
import { SiteContent } from '../scripts/site-content.mjs'
import { SourceTexts } from '../scripts/source-texts.mjs'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

TestTimeLimit.followTestProfile()

class ContentFiles {
  /** @returns {string[]} */
  static onDisk() {
    return [...SiteContent.sources.keys()].filter(file => !path.basename(file).startsWith('.'))
  }

  /** @returns {Set<string>} */
  static referenced() {
    const files = new Set([SiteContent.listFile])
    for (const generated of SiteContent.generatedFiles()) {
      for (const file of SiteContent.referencedFiles(path.join(SiteContent.contentFolder, generated.source))) files.add(file)
    }
    return files
  }
}

class PageData {
  static READ_FILES = /\.(html|json)$/
  /** @type {Set<string>} */
  static files = new Set()
  /** @type {Map<string, string>} */
  static texts = new Map()

  static serviceInitLimit = 1_048_576
  static client = path.join(SiteContent.website, 'client')

  static async preload() {
    const files = await SourceTexts.filesIn(PageData.client)
    PageData.files = new Set(files)
    PageData.texts = await SourceTexts.ofFiles(files.filter(file => PageData.READ_FILES.test(file)))
  }

  /** @returns {string[]} */
  static namesInTemplates() {
    const templates = [...PageData.texts].filter(([file]) => file.endsWith('.html'))
    const texts = templates.map(([, text]) => text)
    const passed = texts.map(text => text.replace(/(\w+)\.\w+\([^)]*\)/g, (call, owner) => PageData.isScriptService(owner) ? '' : call))
    return [...new Set(passed.flatMap(text => [...text.matchAll(/\bdata\.(\w+)/g)].map(match => match[1])))]
  }

  /**
   * @param {string} instance
   * @returns {boolean}
   */
  static isScriptService(instance) {
    const name = `${instance[0].toUpperCase()}${instance.slice(1)}Service`
    return ['js', 'ts'].some(extension => PageData.files.has(path.join(PageData.client, 'services', `${name}.${extension}`)))
  }

  /**
   * @param {string} name
   * @returns {number}
   */
  static bytes(name) {
    const text = PageData.texts.get(path.join(PageData.client, 'shared', 'data', `${name}.json`))
    if (text === undefined) throw new Error(`client/shared/data/${name}.json does not exist`)
    return Buffer.byteLength(text)
  }
}

beforeAll(SiteContent.preload, TestTimeLimit.READING_MILLISECONDS)
beforeAll(PageData.preload, TestTimeLimit.READING_MILLISECONDS)

describe('site data is generated from website/content', () => {
  test('every generated file matches website/content; edit website/content, then run bun run content', () => {
    const staleFiles = SiteContent.generatedFiles()
      .filter(file => PageData.texts.get(SiteContent.outputPath(file)) !== SiteContent.render(file))
      .map(file => file.output)
    expect(staleFiles).toEqual([])
  })

  test('every file under website/content is part of a generated file', () => {
    const referenced = ContentFiles.referenced()
    const unused = ContentFiles.onDisk().filter(file => !referenced.has(file))
    expect(unused.map(file => path.relative(SiteContent.contentFolder, file))).toEqual([])
  })
})

class RunFiles {
  static fyloSettings = { name: 'server/application.json', code: '{"datasource":{"driver":"byckr","url":"/data"}}' }
  static sqliteSettings = { name: 'server/application.json', code: '{"datasource":{"driver":"sqlite","url":"sqlite://data.db"}}' }
  static controller = { name: 'server/controllers/EventsController.py', code: 'class EventsController: pass', run: '0123456789abcdef' }
  static service = { name: 'server/services/EventService.py', code: 'class EventService: pass' }
  static testUnit = { name: 'server/tests/EventServiceTest.py', code: '@Test(EventTestSetup)\nclass EventServiceTest: pass' }
}

describe('examples that need FYLO or check their test units are marked recorded only', () => {
  test('every runnable file of an example whose settings use FYLO is recorded only, because it needs FYLO', () => {
    const example = SiteContent.withRecordedOnlyRuns({ files: [RunFiles.fyloSettings, RunFiles.controller, RunFiles.service] })
    expect(example.files).toEqual([RunFiles.fyloSettings, { ...RunFiles.controller, recordedOnly: 'fylo' }, RunFiles.service])
  })

  test('every runnable file of an example with a test unit is recorded only, because its test units check it', () => {
    const example = SiteContent.withRecordedOnlyRuns({ files: [RunFiles.controller, RunFiles.service, RunFiles.testUnit] })
    expect(example.files).toEqual([{ ...RunFiles.controller, recordedOnly: 'tests' }, RunFiles.service, RunFiles.testUnit])
  })

  test('the generated site data marks the 13 FYLO runs and the 4 test-unit runs', () => {
    /** @type {Record<string, number>} */
    const counts = { fylo: 0, tests: 0 }
    JSON.stringify(SiteContent.data('docs.json'), (key, value) => {
      if (key === 'recordedOnly') counts[value] += 1
      return value
    })
    expect(counts).toEqual({ fylo: 13, tests: 4 })
  })

  test('an example with other settings has no recorded-only mark', () => {
    const example = { files: [RunFiles.sqliteSettings, RunFiles.controller] }
    expect(SiteContent.withRecordedOnlyRuns(example)).toBe(example)
  })

  test('a settings file whose code is not text is not read', () => {
    const example = { files: [{ name: 'server/application.json', code: { file: 'application.json' } }, RunFiles.controller] }
    expect(SiteContent.withRecordedOnlyRuns(example)).toBe(example)
  })

  test('a value without a file list is left as it is', () => {
    const value = { title: 'Server data' }
    expect(SiteContent.withRecordedOnlyRuns(value)).toBe(value)
  })
})

describe('the docs guide reads in order', () => {
  test('the reading order is the groups, in order, and every topic is in one group', () => {
    /** @type {{ order: string[], groups: { topics: string[] }[], topics: Record<string, { before?: string[] }>, redirects?: Record<string, string> }} */
    const docs = SiteContent.data('docs.json')
    expect(docs.order).toEqual(docs.groups.flatMap(group => group.topics))
    expect(new Set(docs.order).size).toBe(docs.order.length)
    expect(Object.keys(docs.topics).sort()).toEqual([...docs.order].sort())
  })

  test('every "before" link and every old URL leads to a topic', () => {
    /** @type {{ order: string[], groups: { topics: string[] }[], topics: Record<string, { before?: string[] }>, redirects?: Record<string, string> }} */
    const docs = SiteContent.data('docs.json')
    for (const topic of Object.values(docs.topics)) {
      for (const slug of topic.before ?? []) expect(docs.topics[slug]).toBeDefined()
    }
    for (const [old, target] of Object.entries(docs.redirects ?? {})) {
      expect(docs.topics[old]).toBeUndefined()
      expect(docs.topics[target]).toBeDefined()
    }
  })
})

class RetiredName {
  static guides = ['README.md', 'docs/APPLICATION_EVENTS.md'].map(file => path.join(SiteContent.website, '..', file))
  /** @type {Map<string, string>} */
  static guideTexts = new Map()

  static async preload() {
    RetiredName.guideTexts = await SourceTexts.ofFiles(RetiredName.guides)
  }

  /**
   * @param {RegExp} name
   * @param {RegExp} explanation
   * @returns {string[]}
   */
  static sentencesThatStillTeach(name, explanation) {
    const texts = [...ContentFiles.onDisk().map(file => SiteContent.readText(file)), ...RetiredName.guideTexts.values()]
    const sentences = texts.flatMap(text => text.split(/\.\s/))
    return sentences.filter(sentence => name.test(sentence) && !explanation.test(sentence))
  }
}

describe('the data a page passes to a service fits in one WebAssembly init request', () => {
  test('every data file that a template passes to a WebAssembly service is at most 1 MiB', () => {
    const oversized = PageData.namesInTemplates().filter(name => PageData.bytes(name) > PageData.serviceInitLimit)
    expect(oversized).toEqual([])
  })
})

describe('the docs do not teach retired names', () => {
  beforeAll(RetiredName.preload, TestTimeLimit.READING_MILLISECONDS)

  test('a sentence that names cacheManager says that it was removed (ADR 0087)', () => {
    expect(RetiredName.sentencesThatStillTeach(/cacheManager/, /\b(removed|refused)\b/)).toEqual([])
  })

  test('a sentence that names the clients folder says that remotes replaced it (ADR 0088)', () => {
    expect(RetiredName.sentencesThatStillTeach(/\b(client|server)\/clients\b/, /\b(alias|remotes)\b/)).toEqual([])
  })
})
