import { afterAll, afterEach, beforeAll, describe, expect, test } from 'bun:test'
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { SiteContent } from '../scripts/site-content.mjs'
import { SourceTexts } from '../scripts/source-texts.mjs'
import { TestTimeLimit } from './helpers/TestTimeLimit.js'

class SourceFolder {
  static TEXTS = { 'page.json': '{"title":"A page"}', 'docs/one.md': 'one', 'docs/deep/two.md': 'zwei ü', 'empty.txt': '' }
  static location = ''

  static async make() {
    SourceFolder.location = await mkdtemp(path.join(tmpdir(), 'kyckr-source-texts-'))
    await mkdir(SourceFolder.file('docs/deep'), { recursive: true })
    await Promise.all(Object.entries(SourceFolder.TEXTS).map(([name, text]) => writeFile(SourceFolder.file(name), text)))
  }

  static async remove() {
    await rm(SourceFolder.location, { recursive: true, force: true })
  }

  static forgetSources() {
    SiteContent.sources = new Map()
  }

  /**
   * @param {string} name
   * @returns {string}
   */
  static file(name) {
    return path.join(SourceFolder.location, name)
  }

  /**
   * @param {Map<string, string>} texts
   * @returns {Record<string, string>}
   */
  static byName(texts) {
    const named = [...texts].map(([file, text]) => [path.relative(SourceFolder.location, file).split(path.sep).join('/'), text])
    return Object.fromEntries(named)
  }
}

beforeAll(SourceFolder.make, TestTimeLimit.READING_MILLISECONDS)
afterEach(SourceFolder.forgetSources)
afterAll(SourceFolder.remove, TestTimeLimit.READING_MILLISECONDS)

describe('the site reads many source files at once', () => {
  test('a folder gives the text of every file in it and below it', async () => {
    const texts = await SourceTexts.inFolder(SourceFolder.location)
    expect(SourceFolder.byName(texts)).toEqual(SourceFolder.TEXTS)
  })

  test('more files than readers are all read, in the order they were asked for', async () => {
    const names = ['empty.txt', 'page.json', 'docs/one.md', 'docs/deep/two.md']
    const texts = await SourceTexts.ofFiles(names.map(name => SourceFolder.file(name)), 'utf8', 2)
    expect(Object.keys(SourceFolder.byName(texts))).toEqual(names)
    expect(SourceFolder.byName(texts)).toEqual(SourceFolder.TEXTS)
  })

  test('a file that does not exist fails the reading', async () => {
    const files = ['docs/one.md', 'missing.md'].map(name => SourceFolder.file(name))
    await expect(SourceTexts.ofFiles(files)).rejects.toThrow('ENOENT')
  })

  test('loaded site content is not read from the disk again', () => {
    const page = path.join(SiteContent.contentFolder, 'not-on-disk', 'page.json')
    const intro = path.join(SiteContent.contentFolder, 'not-on-disk', 'intro.md')
    SiteContent.sources = new Map([[page, '{"title":"A page","body":{"file":"intro.md"}}'], [intro, 'Hello']])
    expect(SiteContent.load(page)).toEqual({ title: 'A page', body: 'Hello' })
    expect(SiteContent.referencedFiles(page)).toEqual([page, intro])
  })

  test('site content that was not loaded is read from the disk', () => {
    expect(SiteContent.load(SourceFolder.file('page.json'))).toEqual({ title: 'A page' })
  })
})
