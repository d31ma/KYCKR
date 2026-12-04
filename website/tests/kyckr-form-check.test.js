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

  test('a combined yckr --kw --k line is a launcher form, not checked here', () => {
    expect(KyckrFormScan.parse('yckr --kw --k test --coverage')).toBeUndefined()
  })

  test('only the flags right after the form count, not the words of the prose after it', () => {
    expect(KyckrFormScan.parse('yckr --k test --coverage fails on the same report')).toEqual({ subcommand: 'test', flags: ['--coverage'] })
  })

  test('a second plain word is the nested subcommand of the form', () => {
    expect(KyckrFormScan.parse('yckr --k handler invoke --route /x --method GET')).toEqual({ subcommand: 'handler', nested: 'invoke', flags: ['--route', '--method'] })
  })

  test('a path argument does not stop the flags after it', () => {
    expect(KyckrFormScan.parse('yckr --k serve ./project --port 8080')).toEqual({ subcommand: 'serve', flags: ['--port'] })
  })

  test('a frontend-only yckr --kw line is not a backend form', () => {
    expect(KyckrFormScan.parse('yckr --kw serve --port 8080')).toBeUndefined()
  })

  test('a line with no subcommand is not a form', () => {
    expect(KyckrFormScan.parse('yckr --k')).toBeUndefined()
  })
})

describe('the scan reads every form of the docs, whatever block holds it', () => {
  test('a line with two forms gives both of them', () => {
    const folder = contentFolder({ 'docs/a/section.json': '{"body": "Run yckr --k test --coverage then yckr --k doctor."}\n' })
    try {
      expect(KyckrFormScan.forms(folder)).toEqual([
        { file: 'docs/a/section.json', line: 1, subcommand: 'test', flags: ['--coverage'] },
        { file: 'docs/a/section.json', line: 1, subcommand: 'doctor', flags: [] },
      ])
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a placeholder line is counted and reported as having no form', () => {
    const folder = contentFolder({ 'docs/a/options.txt': 'yckr --k <command> --help\n' })
    try {
      expect(KyckrFormScan.inventory(folder)).toEqual({
        lines: 1,
        forms: [],
        unmatched: [{ file: 'docs/a/options.txt', line: 1 }],
      })
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a combined yckr --kw --k line is counted as a line but is not a backend form', () => {
    const folder = contentFolder({ 'docs/a/preview.sh': 'yckr --kw --k preview\n' })
    try {
      expect(KyckrFormScan.inventory(folder)).toEqual({ lines: 0, forms: [], unmatched: [] })
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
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

  test('a nested form asks the help of the nested subcommand for its flags', async () => {
    const engine = engineFolder(`if (process.argv[2] === 'help' && process.argv.length === 4) console.log('handler help\\n  invoke  Invoke one')
if (process.argv[2] === 'help' && process.argv[3] === 'handler' && process.argv[4] === 'invoke') console.log('--route <ROUTE> --method <METHOD>')`)
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k handler invoke --route /x\n' })
    try {
      const report = await KyckrFormCheck.run(folder, engine)
      expect(report.failures).toEqual([])
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('the report counts the lines with a form and lists the lines with none', async () => {
    const engine = engineFolder(`if (process.argv[2] === 'help') console.log('serve  Serve it\\n  --port <PORT>')`)
    const folder = contentFolder({ 'docs/a/example.sh': 'yckr --k serve --port 8080\nyckr --k <command> --help\n' })
    try {
      const report = await KyckrFormCheck.run(folder, engine)
      expect(report.lines).toBe(2)
      expect(report.unmatched).toEqual([{ file: 'docs/a/example.sh', line: 2 }])
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  test('a missing engine path is refused with the variable name', async () => {
    await expect(KyckrFormCheck.run(contentFolder({}), '')).rejects.toThrow('KYCKR_BIN')
  })
})
