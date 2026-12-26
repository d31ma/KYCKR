import { existsSync } from 'node:fs'
import path from 'node:path'

export class ClientTool {
  static setting = 'KYCKR_SNIPPETS_CLIENT_TOOL'
  static missingReason = `kyckr does not build client files; set ${ClientTool.setting} to the client tool to check this example`

  /**
   * @param {NodeJS.ProcessEnv} environment
   * @returns {string | undefined}
   */
  static find(environment) {
    const given = environment[ClientTool.setting]
    return given ? ClientTool.checked(path.resolve(given)) : undefined
  }

  /**
   * @param {string} file
   * @returns {string}
   */
  static checked(file) {
    if (!existsSync(file)) throw new Error(`${ClientTool.setting} does not exist: ${file}`)
    return file
  }
}
