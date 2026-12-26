import { BackendKeyFile } from '../../scripts/release/backend-key-file.mjs'
import { withServer } from '../../scripts/release/server-probe.mjs'

/** @typedef {import('../../scripts/release/server-probe.mjs').ProbeRequest} ProbeRequest */
/** @typedef {(request: ProbeRequest, secretHeaders: Record<string, string>) => Promise<void>} BackendProbe */

export class KyckrServer {
  static readinessSetting = 'KYCKR_SNIPPETS_READINESS_SECONDS'
  static readinessSeconds = 120
  static millisecondsPerSecond = 1000

  /**
   * @param {string} binary
   * @param {import('../../scripts/release/backend-key-file.mjs').BackendKey} key
   */
  constructor(binary, key) {
    this.binary = binary
    this.keyPath = key.path
    this.secretHeaders = BackendKeyFile.headers(key.secret)
  }

  /**
   * @param {string} binary
   * @param {string} keyFolder
   * @returns {Promise<KyckrServer>}
   */
  static async create(binary, keyFolder) {
    return new KyckrServer(binary, await BackendKeyFile.write(keyFolder))
  }

  /**
   * @param {NodeJS.ProcessEnv} environment
   * @returns {number}
   */
  static readinessMilliseconds(environment) {
    return Number(environment[KyckrServer.readinessSetting] ?? KyckrServer.readinessSeconds) * KyckrServer.millisecondsPerSecond
  }

  /**
   * @param {string} project
   * @param {BackendProbe} probe
   * @returns {Promise<void>}
   */
  run(project, probe) {
    const options = { readinessTimeoutMilliseconds: KyckrServer.readinessMilliseconds(process.env) }
    return withServer(this.binary, this.serveArguments(project), request => probe(this.withSecret(request), this.secretHeaders), options)
  }

  /**
   * @param {string} project
   * @returns {string[]}
   */
  serveArguments(project) {
    return ['serve', project, '--key-file', this.keyPath]
  }

  /**
   * @param {ProbeRequest} request
   * @returns {ProbeRequest}
   */
  withSecret(request) {
    return (path, options = {}) => request(path, { ...options, headers: { ...Object.fromEntries(new Headers(options.headers)), ...this.secretHeaders } })
  }
}
