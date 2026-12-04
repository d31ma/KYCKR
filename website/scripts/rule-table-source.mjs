import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { RuleTableParser } from './rule-table-parser.mjs'

/** @typedef {import('./rule-table-parser.mjs').RuleTable} RuleTable */
/** @typedef {{ repository: string, commit?: string, path: string }} RuleSource */
/** @typedef {{ sources: RuleSource[], table: RuleTable }} RuleTableCopy */

export class RuleTableSource {
  static copyFile = fileURLToPath(new URL('./annotation-rule-table.json', import.meta.url))
  static repositoryRoot = fileURLToPath(new URL('../..', import.meta.url))
  static thisRepository = 'd31ma/KYCKR'
  static cloneNames = ['YCKR', 'DYCKR']

  /** @returns {RuleTableCopy} */
  static copy() {
    return JSON.parse(readFileSync(RuleTableSource.copyFile, 'utf8'))
  }

  /**
   * @param {RuleSource[]} sources
   * @returns {RuleTable | undefined}
   */
  static parse(sources) {
    const texts = sources.map(source => RuleTableSource.text(source))
    return RuleTableSource.parseAll(texts)
  }

  /**
   * @param {(string | undefined)[]} texts
   * @returns {RuleTable | undefined}
   */
  static parseAll(texts) {
    if (texts.includes(undefined)) return undefined
    return RuleTableParser.parse(texts.join('\n'))
  }

  /**
   * @param {RuleSource[]} sources
   * @returns {void}
   */
  static write(sources) {
    const table = RuleTableSource.parse(sources)
    if (!table) throw new Error('a source of the annotation rule table is not on this machine')
    writeFileSync(RuleTableSource.copyFile, `${JSON.stringify({ sources, table }, null, 2)}\n`)
  }

  /**
   * @param {RuleSource} source
   * @returns {string | undefined}
   */
  static text(source) {
    if (source.repository === RuleTableSource.thisRepository) return readFileSync(path.join(RuleTableSource.repositoryRoot, source.path), 'utf8')
    return RuleTableSource.committedText(source)
  }

  /**
   * @param {RuleSource} source
   * @returns {string | undefined}
   */
  static committedText(source) {
    const commit = String(source.commit)
    const clone = RuleTableSource.clones().find(folder => RuleTableSource.git(folder, ['cat-file', '-e', `${commit}^{commit}`]) !== undefined)
    return clone && RuleTableSource.git(clone, ['show', `${commit}:${source.path}`])
  }

  /** @returns {string[]} */
  static clones() {
    const parents = [path.dirname(RuleTableSource.repositoryRoot), path.dirname(RuleTableSource.mainCheckout())]
    const folders = parents.flatMap(parent => RuleTableSource.cloneNames.map(name => path.join(parent, name)))
    return [...new Set(folders)].filter(folder => existsSync(path.join(folder, '.git')))
  }

  /** @returns {string} */
  static mainCheckout() {
    const commonFolder = RuleTableSource.git(RuleTableSource.repositoryRoot, ['rev-parse', '--path-format=absolute', '--git-common-dir'])
    return path.dirname(commonFolder?.trim() ?? RuleTableSource.repositoryRoot)
  }

  /**
   * @param {string} folder
   * @param {string[]} words
   * @returns {string | undefined}
   */
  static git(folder, words) {
    const result = spawnSync('git', ['-C', folder, ...words], { encoding: 'utf8' })
    return result.status === 0 ? result.stdout : undefined
  }
}
