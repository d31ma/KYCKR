import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'

export class FyloStaging {
  static settingsFile = 'server/application.json'
  static programNames = ['byckr', 'fylo']

  /**
   * @param {{name: string, code: string}[]} files
   * @param {(name: string) => Promise<boolean>} isAvailable
   * @returns {Promise<string[]>}
   */
  static async tools(files, isAvailable) {
    if (!FyloStaging.isNeeded(files)) return []
    return [await FyloStaging.firstAvailable(isAvailable)]
  }

  /**
   * @param {{name: string, code: string}[]} files
   * @returns {boolean}
   */
  static isNeeded(files) {
    const settings = files.find(file => file.name === FyloStaging.settingsFile)
    return settings !== undefined && FyloStaging.isFylo(JSON.parse(settings.code))
  }

  /**
   * @param {(name: string) => Promise<boolean>} isAvailable
   * @returns {Promise<string>}
   */
  static async firstAvailable(isAvailable) {
    for (const name of FyloStaging.programNames) {
      if (await isAvailable(name)) return name
    }
    return FyloStaging.programNames[0]
  }

  /** @param {string} root */
  static prepare(root) {
    const settingsPath = path.join(root, FyloStaging.settingsFile)
    if (!existsSync(settingsPath)) return
    const settings = JSON.parse(readFileSync(settingsPath, 'utf8'))
    if (!FyloStaging.isFylo(settings)) return
    const dataRoot = `${root}.fylo`
    rmSync(dataRoot, { recursive: true, force: true })
    mkdirSync(dataRoot, { recursive: true })
    settings.datasource.url = realpathSync(dataRoot)
    writeFileSync(settingsPath, JSON.stringify(settings))
  }

  /**
   * @param {{datasource?: {driver?: string}}} settings
   * @returns {boolean}
   */
  static isFylo(settings) {
    return settings.datasource?.driver === 'byckr'
  }
}
