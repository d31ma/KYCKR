import { describe, expect, test } from 'bun:test'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { KyckrFormCheck } from '../scripts/kyckr-form-check.mjs'
import { KyckrFormScan } from '../scripts/kyckr-form-scan.mjs'

/** @param {Record<string, string>} files @returns {string} */
function contentFolder(files) {
  const folder = mkdtempSync(path.join(tmpdir(), 'kyckr-form-scan-'))
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(folder, name)), { recursive: true })
    writeFileSync(path.join(folder, name), text)
  }
  return folder
}

/** @param {string} text @returns {string} */
function engineFolder(text) {
  const folder = mkdtempSync(path.join(tmpdir(), 'kyckr-form-engine-'))
  const engine = path.join(folder, 'kyckr')
  writeFileSync(engine, `#!/usr/bin/env node\n${text}\n`)
  chmodSync(engine, 0o755)
  return engine
}

describe('the scan finds the yckr --k forms of the docs', () => {
  test('a yckr --k line gives its subcommand and its flags', () => {
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k serve --port 8080\n' })
    try {
      expect(KyckrFormScan.forms(folder)).toEqual([
        { file: 'docs/a/example.sh', line: 1, subcommand: 'serve', flags: ['--port'] },
      ])
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a line with yckr --kw before --k still gives the backend subcommand', () => {
    expect(KyckrFormScan.parse('yckr --kw --k test --coverage')).toEqual({ subcommand: 'test', flags: ['--coverage'] })
  })

  test('a frontend-only yckr --kw line is not a backend form', () => {
    expect(KyckrFormScan.parse('yckr --kw serve --port 8080')).toBeUndefined()
  })

  test('a line with no subcommand is not a form', () => {
    expect(KyckrFormScan.parse('yckr --k')).toBeUndefined()
  })
})

describe('the check confirms each form against the built engine help', () => {
  test('a form whose subcommand and flags the help names passes', async () => {
    const engine = engineFolder(`if (process.argv[2] === 'help') console.log('serve  Serve it\\n  --port <PORT>')`)
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k serve --port 8080\n' })
    try {
      const report = await KyckrFormCheck.run(folder, engine)
      expect(report.failures).toEqual([])
      expect(report.checked).toBe(1)
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a flag the help does not name fails with the file and line', async () => {
    const engine = engineFolder(`if (process.argv[2] === 'help') console.log('serve  Serve it')`)
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k serve --port 8080\n' })
    try {
      const report = await KyckrFormCheck.run(folder, engine)
      expect(report.failures).toEqual([{ file: 'docs/a/example.sh', line: 1, reason: 'the help of serve does not name --port' }])
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('the check asks for help with the help subcommand, never by starting the form', async () => {
    const engine = engineFolder(`require('node:fs').appendFileSync(process.env.KYCKR_CALLS, process.argv.slice(2).join(' ') + '\\n')`)
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k serve\n' })
    const calls = path.join(folder, 'calls.txt')
    process.env.KYCKR_CALLS = calls
    try {
      await KyckrFormCheck.run(folder, engine)
      expect(readFileSync(calls, 'utf8').trim()).toBe('help serve')
    } finally {
      delete process.env.KYCKR_CALLS
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a missing engine path is refused with the variable name', async () => {
    await expect(KyckrFormCheck.run(contentFolder({}), '')).rejects.toThrow('KYCKR_BIN')
  })
})
