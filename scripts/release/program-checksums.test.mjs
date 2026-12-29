import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, test } from 'node:test'

class StagedRelease {
  static ROOT = fileURLToPath(new URL('../../', import.meta.url))
  static VERSION = '26.12.05.01'
  /** @type {string | undefined} */
  static shared
  static BUNDLE = `kyckr-${StagedRelease.VERSION}-sbom.cdx.tar.gz`
  static ENDING = '.sha256'
  static EXECUTABLE_MODE = 0o755
  static LAYOUT_STEP = 'Lay the dry-run executables out as a release, with license files and checksums'
  static NAMES_STEP = 'Check the release holds only kyckr files, checksums, signatures and license files'
  static VERIFY_STEP = 'Verify release checksums'
  static SIGN_STEP = 'Sign every release asset with the workflow identity'
  static SIGNER = '#!/bin/sh\nset -eu\nprintf \'signed\\n\' > "$4"\n'
  static PUBLISHER = '#!/bin/sh\nset -eu\nmkdir uploaded\nfor word in "$@"; do\n  shift\n  case "$word" in release/*) set -- "$@" "$word" ;; esac\ndone\ncp "$@" uploaded/\n'
  static SCRIPT = 'scripts/release/program-checksums.mjs'
  static LATE_CHANGE = { name: 'Change a program late', run: 'printf late >> release/kyckr-linux-arm64' }

  /** @returns {Record<string, any>} */
  static jobs() {
    return Bun.YAML.parse(readFileSync(join(StagedRelease.ROOT, '.github/workflows/publish.yml'), 'utf8')).jobs
  }

  /** @param {string} job @returns {string[]} */
  static programs(job) {
    return StagedRelease.jobs()[job].strategy.matrix.include.map((entry) => entry.asset)
  }

  /** @param {string} job @returns {Record<string, any>[]} */
  static commands(job) {
    return StagedRelease.jobs()[job].steps.filter((step) => step.run !== undefined)
  }

  /** @param {string} name @returns {Record<string, any>} */
  static verifyStep(name) {
    const step = StagedRelease.commands('verify-release').find((candidate) => candidate.name === name)
    assert.ok(step, `step ${name} is missing`)
    return step
  }

  /** @returns {string} */
  static programFolder() {
    const folder = mkdtempSync(join(tmpdir(), 'program-checksums-'))
    mkdirSync(join(folder, 'release'))
    for (const name of StagedRelease.programs('build')) writeFileSync(join(folder, 'release', name), `program ${name}\n`)
    return folder
  }

  /** @returns {string} */
  static folder() {
    const folder = StagedRelease.programFolder()
    for (const name of ['runner', 'tools']) mkdirSync(join(folder, name))
    for (const name of ['LICENSE', 'NOTICE']) writeFileSync(join(folder, name), `${name}\n`)
    writeFileSync(join(folder, 'CHANGELOG.md'), `## [${StagedRelease.VERSION}] - 2026-12-28\n\nNotes.\n`)
    writeFileSync(join(folder, 'tools/cosign'), StagedRelease.SIGNER, { mode: StagedRelease.EXECUTABLE_MODE })
    writeFileSync(join(folder, 'tools/gh'), StagedRelease.PUBLISHER, { mode: StagedRelease.EXECUTABLE_MODE })
    cpSync(join(StagedRelease.ROOT, StagedRelease.SCRIPT), join(folder, StagedRelease.SCRIPT))
    return folder
  }

  /** @param {string} text @param {string} asset @returns {string} */
  static resolve(text, asset) {
    return text
      .replaceAll('${{ needs.validate.outputs.version }}', StagedRelease.VERSION)
      .replaceAll('${{ needs.validate.outputs.tag }}', `v${StagedRelease.VERSION}`)
      .replaceAll('${{ matrix.asset }}', asset)
  }

  /** @param {string} folder @param {Record<string, any>} step @param {string} [asset] @returns {{ status: number | null, text: string }} */
  static run(folder, step, asset = '') {
    const settings = Object.entries(step.env ?? {}).map(([name, value]) => [name, StagedRelease.resolve(value, asset)])
    const result = spawnSync('bash', ['-e', '-c', StagedRelease.resolve(step.run, asset)], {
      cwd: join(folder, step['working-directory'] ?? '.'),
      encoding: 'utf8',
      env: {
        ...process.env,
        ...Object.fromEntries(settings),
        PATH: `${join(folder, 'tools')}${delimiter}${process.env.PATH}`,
        RUNNER_TEMP: join(folder, 'runner'),
      },
    })
    return { status: result.status, text: `${step.name}: ${result.stdout}${result.stderr}` }
  }

  /** @param {string} folder @param {Record<string, any>} step @param {string} [asset] */
  static mustRun(folder, step, asset) {
    const answer = StagedRelease.run(folder, step, asset)
    assert.equal(answer.status, 0, answer.text)
  }

  /** @param {Record<string, any>[]} steps @returns {string} */
  static staged(steps) {
    const folder = StagedRelease.folder()
    writeFileSync(join(folder, 'release', StagedRelease.BUNDLE), 'bundle\n')
    for (const step of steps) StagedRelease.mustRun(folder, step)
    return join(folder, 'uploaded')
  }

  /** @returns {string} */
  static uploaded() {
    StagedRelease.shared ??= StagedRelease.staged(StagedRelease.commands('stage-release'))
    return StagedRelease.shared
  }

  /** @param {string} record @returns {string} */
  static checkedFolder(record) {
    const folder = StagedRelease.programFolder()
    const sums = createHash('sha256').update('program kyckr-linux-x64\n').digest('hex')
    writeFileSync(join(folder, 'release/SHA256SUMS'), `${sums}  kyckr-linux-x64\n`)
    if (record !== '') writeFileSync(join(folder, 'release/kyckr-linux-arm64.sha256'), record)
    return folder
  }

  /** @param {string} record @returns {number | null} */
  static verified(record) {
    return StagedRelease.run(StagedRelease.checkedFolder(record), StagedRelease.verifyStep(StagedRelease.VERIFY_STEP), 'kyckr-linux-arm64').status
  }

  /** @returns {string} */
  static dryRun() {
    const folder = StagedRelease.folder()
    StagedRelease.mustRun(folder, StagedRelease.verifyStep(StagedRelease.LAYOUT_STEP))
    return folder
  }

  /** @param {string} folder @returns {string[]} */
  static faults(folder) {
    return StagedRelease.programs('build').filter((name) => !StagedRelease.isCovered(folder, name))
  }

  /** @param {string} folder @param {string} name @returns {boolean} */
  static isCovered(folder, name) {
    const record = join(folder, `${name}${StagedRelease.ENDING}`)
    const sum = createHash('sha256').update(readFileSync(join(folder, name))).digest('hex')
    return existsSync(record) && readFileSync(record, 'utf8') === `${sum}  ${name}\n`
  }

  /** @param {string} folder @param {string} name @returns {number | null} */
  static systemCheck(folder, name) {
    return spawnSync('shasum', ['-a', '256', '-c', `${name}${StagedRelease.ENDING}`], { cwd: folder }).status
  }

  /** @param {string} folder @param {string[]} words */
  static command(folder, words) {
    return spawnSync('node', [join(StagedRelease.ROOT, StagedRelease.SCRIPT), ...words], { cwd: folder, encoding: 'utf8' })
  }
}

describe('the staged release', () => {
  test('uploads a checksum file beside every program, made from the uploaded bytes', () => {
    assert.deepEqual(StagedRelease.faults(StagedRelease.uploaded()), [])
  })

  test('uploads checksum files that shasum accepts', () => {
    const uploaded = StagedRelease.uploaded()
    for (const name of StagedRelease.programs('build')) assert.equal(StagedRelease.systemCheck(uploaded, name), 0, name)
  })

  test('lists and signs every checksum file like the other files', () => {
    const uploaded = StagedRelease.uploaded()
    const listed = readFileSync(join(uploaded, 'SHA256SUMS'), 'utf8')
    for (const name of StagedRelease.programs('build')) {
      assert.ok(listed.includes(`  ${name}${StagedRelease.ENDING}\n`), name)
      assert.ok(existsSync(join(uploaded, `${name}${StagedRelease.ENDING}.sigstore.json`)), name)
    }
  })

  test('has checksum files only for the programs', () => {
    const uploaded = StagedRelease.uploaded()
    const records = readdirSync(uploaded).filter((name) => name.endsWith(StagedRelease.ENDING))
    assert.deepEqual(records.sort(), StagedRelease.programs('build').map((name) => `${name}${StagedRelease.ENDING}`).sort())
  })

  test('is found faulty when a step changes a program after its checksum', () => {
    const steps = StagedRelease.commands('stage-release').filter((step) => step.name !== StagedRelease.SIGN_STEP)
    const late = [...steps.slice(0, -1), StagedRelease.LATE_CHANGE, ...steps.slice(-1)]
    assert.deepEqual(StagedRelease.faults(StagedRelease.staged(late)), ['kyckr-linux-arm64'])
  })
})

describe('the release check', () => {
  test('runs for every program that is built', () => {
    assert.deepEqual(StagedRelease.programs('verify-release'), StagedRelease.programs('build'))
  })

  test('accepts the files of a dry run on every platform', () => {
    const folder = StagedRelease.dryRun()
    assert.deepEqual(StagedRelease.faults(join(folder, 'release')), [])
    StagedRelease.mustRun(folder, StagedRelease.verifyStep(StagedRelease.NAMES_STEP))
    for (const name of StagedRelease.programs('build')) StagedRelease.mustRun(folder, StagedRelease.verifyStep(StagedRelease.VERIFY_STEP), name)
  })

  test('accepts a checksum file that states the checksum of the program', () => {
    const sum = createHash('sha256').update('program kyckr-linux-arm64\n').digest('hex')
    assert.equal(StagedRelease.verified(`${sum}  kyckr-linux-arm64\n`), 0)
  })

  test('refuses a release without the checksum file of a program', () => {
    assert.notEqual(StagedRelease.verified(''), 0)
  })

  test('refuses a checksum file that states another checksum', () => {
    assert.notEqual(StagedRelease.verified(`${'0'.repeat(64)}  kyckr-linux-arm64\n`), 0)
  })
})

describe('the checksum command', () => {
  test('writes one line that shasum accepts for each program', () => {
    const release = join(StagedRelease.programFolder(), 'release')
    const answer = StagedRelease.command(release, ['.'])
    assert.equal(answer.status, 0, answer.stderr)
    assert.deepEqual(StagedRelease.faults(release), [])
    for (const name of StagedRelease.programs('build')) assert.equal(StagedRelease.systemCheck(release, name), 0, name)
  })

  test('refuses a folder where a program is missing and names it', () => {
    const release = join(StagedRelease.programFolder(), 'release')
    rmSync(join(release, 'kyckr-macos-x64'))
    const answer = StagedRelease.command(release, ['.'])
    assert.equal(answer.status, 1)
    assert.match(answer.stderr, /kyckr-macos-x64/)
    assert.deepEqual(readdirSync(release).filter((name) => name.endsWith(StagedRelease.ENDING)), [])
  })

  test('refuses a call without a folder', () => {
    const answer = StagedRelease.command(StagedRelease.ROOT, [])
    assert.equal(answer.status, 1)
    assert.match(answer.stderr, /usage: program-checksums\.mjs <folder>/)
  })
})
