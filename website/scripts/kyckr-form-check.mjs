import { spawnSync } from 'node:child_process'
import { KyckrFormScan } from './kyckr-form-scan.mjs'

/** @typedef {{file:string, line:number, reason:string}} KyckrFormFailure */
/** @typedef {{checked:number, failures:KyckrFormFailure[]}} KyckrFormReport */

export class KyckrFormCheck {
  static helpTimeoutMs = 20_000

  /**
   * @param {string} root
   * @param {string | undefined} engine
   * @returns {Promise<KyckrFormReport>}
   */
  static async run(root, engine) {
    KyckrFormCheck.requireEngine(engine)
    const forms = KyckrFormScan.forms(root)
    const failures = forms.flatMap(form => KyckrFormCheck.failuresOf(form, engine))
    return { checked: forms.length, failures }
  }

  /**
   * @param {string | undefined} engine
   * @returns {void}
   */
  static requireEngine(engine) {
    if (!engine) throw new Error('KYCKR_BIN must name the built kyckr engine')
  }

  /**
   * @param {import('./kyckr-form-scan.mjs').KyckrForm} form
   * @param {string} engine
   * @returns {KyckrFormFailure[]}
   */
  static failuresOf(form, engine) {
    const help = KyckrFormCheck.helpOf(form.subcommand, engine)
    if (help.status !== 0) return [KyckrFormCheck.failure(form, `help ${form.subcommand} exited ${help.status}`)]
    return form.flags.filter(flag => !help.text.includes(flag)).map(flag => KyckrFormCheck.failure(form, `the help of ${form.subcommand} does not name ${flag}`))
  }

  /**
   * @param {string} subcommand
   * @param {string} engine
   * @returns {{status: number | null, text: string}}
   */
  static helpOf(subcommand, engine) {
    const result = spawnSync(engine, ['help', subcommand], { encoding: 'utf8', timeout: KyckrFormCheck.helpTimeoutMs })
    return { status: result.status, text: `${result.stdout ?? ''}${result.stderr ?? ''}` }
  }

  /**
   * @param {import('./kyckr-form-scan.mjs').KyckrForm} form
   * @param {string} reason
   * @returns {KyckrFormFailure}
   */
  static failure(form, reason) {
    return { file: form.file, line: form.line, reason }
  }
}
