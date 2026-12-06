import { spawnSync } from 'node:child_process'
import { KyckrFormScan } from './kyckr-form-scan.mjs'

/** @typedef {{file:string, line:number, reason:string}} KyckrFormFailure */
/** @typedef {{lines:number, checked:number, unmatched:{file:string, line:number}[], failures:KyckrFormFailure[]}} KyckrFormReport */
/** @typedef {{status:number | null, text:string}} HelpResult */

export class KyckrFormCheck {
  static helpTimeoutMs = 20_000

  /**
   * @param {string} root
   * @param {string | undefined} engine
   * @returns {Promise<KyckrFormReport>}
   */
  static async run(root, engine) {
    const builtEngine = KyckrFormCheck.requireEngine(engine)
    const inventory = KyckrFormScan.inventory(root)
    const failures = inventory.forms.flatMap(form => KyckrFormCheck.failuresOf(form, builtEngine))
    return { lines: inventory.lines, checked: inventory.forms.length, unmatched: inventory.unmatched, failures }
  }

  /**
   * @param {string | undefined} engine
   * @returns {string}
   */
  static requireEngine(engine) {
    if (!engine) throw new Error('KYCKR_BIN must name the built kyckr engine')
    return engine
  }

  /**
   * @param {import('./kyckr-form-scan.mjs').KyckrForm} form
   * @param {string} engine
   * @returns {KyckrFormFailure[]}
   */
  static failuresOf(form, engine) {
    const top = KyckrFormCheck.helpOf([form.subcommand], engine)
    if (top.status !== 0) return [KyckrFormCheck.failure(form, `help ${form.subcommand} exited ${top.status}`)]
    const command = KyckrFormCheck.commandPath(form, top.text)
    const help = command.length === 1 ? top : KyckrFormCheck.helpOf(command, engine)
    if (help.status !== 0) return [KyckrFormCheck.failure(form, `help ${command.join(' ')} exited ${help.status}`)]
    return form.flags.filter(flag => !help.text.includes(flag)).map(flag => KyckrFormCheck.failure(form, `the help of ${command.join(' ')} does not name ${flag}`))
  }

  /**
   * @param {import('./kyckr-form-scan.mjs').KyckrForm} form
   * @param {string} topHelp
   * @returns {string[]}
   */
  static commandPath(form, topHelp) {
    if (!form.nested) return [form.subcommand]
    return KyckrFormCheck.listsCommand(topHelp, form.nested) ? [form.subcommand, form.nested] : [form.subcommand]
  }

  /**
   * @param {string} help
   * @param {string} command
   * @returns {boolean}
   */
  static listsCommand(help, command) {
    return new RegExp(`^\\s+${command}\\s`, 'm').test(help)
  }

  /**
   * @param {string[]} command
   * @param {string} engine
   * @returns {HelpResult}
   */
  static helpOf(command, engine) {
    const result = spawnSync(engine, ['help', ...command], { encoding: 'utf8', timeout: KyckrFormCheck.helpTimeoutMs })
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
