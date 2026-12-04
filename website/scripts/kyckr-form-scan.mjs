import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'

/** @typedef {{file:string, line:number, subcommand:string, flags:string[]}} KyckrForm */
/** @typedef {{subcommand:string, flags:string[]}} ParsedForm */

export class KyckrFormScan {
  static formPattern = /yckr (?:--kw )?--k ([a-z][a-z-]*)(.*)$/
  static flagPattern = /^--[a-z][a-z-]*$/

  /**
   * @param {string} root
   * @returns {KyckrForm[]}
   */
  static forms(root) {
    return KyckrFormScan.filesUnder(root).flatMap(file => KyckrFormScan.formsIn(root, file))
  }

  /**
   * @param {string} line
   * @returns {ParsedForm | undefined}
   */
  static parse(line) {
    const match = KyckrFormScan.formPattern.exec(line)
    if (!match) return undefined
    return { subcommand: match[1], flags: KyckrFormScan.flagsIn(match[2]) }
  }

  /**
   * @param {string} folder
   * @returns {string[]}
   */
  static filesUnder(folder) {
    return readdirSync(folder, { withFileTypes: true }).flatMap(entry => KyckrFormScan.entryFiles(folder, entry))
  }

  /**
   * @param {string} folder
   * @param {import('node:fs').Dirent} entry
   * @returns {string[]}
   */
  static entryFiles(folder, entry) {
    const full = path.join(folder, entry.name)
    if (entry.isDirectory()) return KyckrFormScan.filesUnder(full)
    return [full]
  }

  /**
   * @param {string} root
   * @param {string} file
   * @returns {KyckrForm[]}
   */
  static formsIn(root, file) {
    const name = path.relative(root, file)
    return readFileSync(file, 'utf8').split('\n').flatMap((text, index) => KyckrFormScan.formAt(name, index + 1, text))
  }

  /**
   * @param {string} file
   * @param {number} line
   * @param {string} text
   * @returns {KyckrForm[]}
   */
  static formAt(file, line, text) {
    const parsed = KyckrFormScan.parse(text)
    if (!parsed) return []
    return [{ file, line, ...parsed }]
  }

  /**
   * @param {string} text
   * @returns {string[]}
   */
  static flagsIn(text) {
    return text.split(/\s+/).filter(token => KyckrFormScan.flagPattern.test(token))
  }
}
