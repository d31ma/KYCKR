import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { KyckrFormCheck } from './kyckr-form-check.mjs'

const contentFolder = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../content')
const report = await KyckrFormCheck.run(contentFolder, process.env.KYCKR_BIN)
console.log(`KYCKR forms: ${report.checked} yckr --k lines checked, ${report.failures.length} failures`)
for (const failure of report.failures) console.log(`FAIL ${failure.file}:${failure.line} ${failure.reason}`)
process.exitCode = report.failures.length ? 1 : 0
