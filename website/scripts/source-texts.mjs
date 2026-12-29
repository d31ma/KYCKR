import { readFile, readdir } from 'node:fs/promises'
import path from 'node:path'

export class SourceTexts {
  static READERS = 128

  /**
   * @param {string} folder
   * @returns {Promise<Map<string, string>>}
   */
  static async inFolder(folder) {
    return SourceTexts.ofFiles(await SourceTexts.filesIn(folder))
  }

  /**
   * @param {string} folder
   * @returns {Promise<string[]>}
   */
  static async filesIn(folder) {
    const entries = await readdir(folder, { withFileTypes: true })
    const files = await Promise.all(entries.map(entry => SourceTexts.filesOf(entry)))
    return files.flat()
  }

  /**
   * @param {import('node:fs').Dirent} entry
   * @returns {Promise<string[]>}
   */
  static async filesOf(entry) {
    const location = path.join(entry.parentPath, entry.name)
    if (entry.isDirectory()) return SourceTexts.filesIn(location)
    return [location]
  }

  /**
   * @param {string[]} files
   * @param {BufferEncoding} [encoding]
   * @param {number} [readers]
   * @returns {Promise<Map<string, string>>}
   */
  static async ofFiles(files, encoding = 'utf8', readers = SourceTexts.READERS) {
    const texts = new Map(files.map(file => [file, '']))
    const waiting = files.values()
    await Promise.all(Array.from({ length: readers }, () => SourceTexts.readInto(texts, waiting, encoding)))
    return texts
  }

  /**
   * @param {Map<string, string>} texts
   * @param {IterableIterator<string>} waiting
   * @param {BufferEncoding} encoding
   */
  static async readInto(texts, waiting, encoding) {
    for (const file of waiting) texts.set(file, await readFile(file, encoding))
  }
}
