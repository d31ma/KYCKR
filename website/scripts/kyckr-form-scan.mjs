import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'

/** @typedef {{file:string, line:number, subcommand:string, nested?:string, flags:string[]}} KyckrForm */
/** @typedef {{subcommand:string, nested?:string, flags:string[]}} ParsedForm */

export class KyckrFormScan {
  static formPattern = /yckr --k ([a-z][a-z-]*)(.*)$/
  static plainWord = /^[a-z][a-z-]*$/
  static flagPattern = /^--[a-z][a-z-]*$/
  static wordStart = /^[a-z]/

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
    const words = match[2].split(/\s+/).filter(word => word.length > 0)
    return KyckrFormScan.shape(match[1], words)
  }

  /**
   * @param {string} subcommand
   * @param {string[]} words
   * @returns {ParsedForm}
   */
  static shape(subcommand, words) {
    const nested = KyckrFormScan.plainWord.test(words[0] ?? '') ? words[0] : undefined
    const rest = nested ? words.slice(1) : words
    const flags = KyckrFormScan.flagsIn(rest)
    return nested ? { subcommand, nested, flags } : { subcommand, flags }
  }

  /**
   * @param {string[]} words
   * @returns {string[]}
   */
  static flagsIn(words) {
    const stop = words.findIndex(word => KyckrFormScan.wordStart.test(word) && !KyckrFormScan.flagPattern.test(word))
    const considered = stop < 0 ? words : words.slice(0, stop)
    return considered.filter(word => KyckrFormScan.flagPattern.test(word))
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
}
