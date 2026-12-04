import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { KyckrFormCheck } from './kyckr-form-check.mjs'

const contentFolder = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../content')
const report = await KyckrFormCheck.run(contentFolder, process.env.KYCKR_BIN)
console.log(`KYCKR forms: ${report.lines} lines with yckr --k, ${report.checked} forms checked, ${report.unmatched.length} lines with no form, ${report.failures.length} failures`)
for (const line of report.unmatched) console.log(`NOT A FORM ${line.file}:${line.line}`)
for (const failure of report.failures) console.log(`FAIL ${failure.file}:${failure.line} ${failure.reason}`)
process.exitCode = report.failures.length ? 1 : 0
