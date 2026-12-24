import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync, cpSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { ReleaseVersion } from './release-version.mjs'

class Samples {
  static RULE_SHA256 = 'db040a86f272b6d980614b4314ddea110c8674347faf5f5d05c83ee25cb2780f'
  static ROOT = new URL('../../', import.meta.url).pathname
  static FILES_STEP = 'Check the version form and the files that carry it'
  static EXECUTABLE_STEP = 'Check the kyckr executable reports the release version'
  static EXECUTABLE_MODE = 0o755
  static FIXTURES = [
    [2026, 12, 20, '26.12.03.07', '26.12.307'],
    [2026, 12, 21, '26.12.04.01', '26.12.401'],
    [2026, 11, 1, '26.11.01.07', '26.11.107'],
    [2026, 11, 2, '26.11.02.01', '26.11.201'],
    [2026, 11, 29, '26.11.05.07', '26.11.507'],
    [2026, 11, 30, '26.11.06.01', '26.11.601'],
    [2026, 8, 31, '26.08.06.01', '26.8.601'],
    [2026, 12, 31, '26.12.05.04', '26.12.504'],
    [2027, 1, 1, '27.01.01.05', '27.1.105'],
    [2027, 1, 4, '27.01.02.01', '27.1.201'],
  ]

  /** @param {string} name @returns {string} */
  static workflow(name) {
    return readFileSync(join(Samples.ROOT, '.github/workflows', name), 'utf8')
  }

  /** @param {string} workflow @param {string} name @returns {string} */
  static runBlock(workflow, name) {
    const lines = workflow.split('\n')
    const start = lines.findIndex((line) => line.trim() === `- name: ${name}`)
    assert.ok(start >= 0, `step ${name} is missing`)
    const run = lines.findIndex((line, index) => index > start && line.trim() === 'run: |')
    const indent = lines[run + 1].search(/\S/)
    const body = []
    for (const line of lines.slice(run + 1)) {
      if (line.trim() !== '' && line.search(/\S/) < indent) break
      body.push(line.slice(indent))
    }
    return body.join('\n')
  }

  /** @param {{ version: string, packageVersion: string, manifest: string }} files @returns {number | null} */
  static runFilesStep(files) {
    const folder = mkdtempSync(join(tmpdir(), 'release-files-'))
    mkdirSync(join(folder, 'website/client'), { recursive: true })
    mkdirSync(join(folder, 'scripts/release'), { recursive: true })
    cpSync(join(Samples.ROOT, 'scripts/release/release-version.mjs'), join(folder, 'scripts/release/release-version.mjs'))
    writeFileSync(join(folder, 'VERSION'), `${files.version}\n`)
    writeFileSync(join(folder, 'package.json'), JSON.stringify({ version: files.packageVersion }))
    writeFileSync(join(folder, 'website/package.json'), JSON.stringify({ version: files.packageVersion }))
    writeFileSync(join(folder, 'website/client/manifest.json'), JSON.stringify({ tac: { application: { version: files.manifest } } }))
    const script = Samples.runBlock(Samples.workflow('publish.yml'), Samples.FILES_STEP)
    return spawnSync('bash', ['-c', script], { cwd: folder, stdio: 'inherit' }).status
  }

  /** @param {string} printed @param {string} version @returns {number | null} */
  static runExecutableStep(printed, version) {
    const folder = mkdtempSync(join(tmpdir(), 'release-executable-'))
    mkdirSync(join(folder, 'release'))
    writeFileSync(join(folder, 'release/kyckr'), `#!/bin/sh\necho '${printed}'\n`, { mode: Samples.EXECUTABLE_MODE })
    const script = Samples.runBlock(Samples.workflow('publish.yml'), Samples.EXECUTABLE_STEP)
      .replaceAll('${{ matrix.asset }}', 'kyckr')
      .replaceAll('${{ needs.validate.outputs.version }}', version)
    return spawnSync('bash', ['-c', script], { cwd: folder, stdio: 'inherit' }).status
  }
}

test('the rule file is an unchanged copy of the shared YCKR file', () => {
  const text = readFileSync(join(Samples.ROOT, 'scripts/release/release-version.mjs'))
  assert.equal(createHash('sha256').update(text).digest('hex'), Samples.RULE_SHA256)
})

for (const [year, month, day, four, three] of Samples.FIXTURES) {
  test(`${year}-${month}-${day} gives ${four} and ${three}`, () => {
    const version = ReleaseVersion.fromDate(year, month, day)
    assert.equal(version.fourPart(), four)
    assert.equal(version.threePart(), three)
    assert.equal(ReleaseVersion.parse(three).fourPart(), four)
  })
}

test('the old tag 26.46.02 still reads and sorts before 26.12.03.07', () => {
  assert.ok(ReleaseVersion.compare(ReleaseVersion.parse('26.46.02'), ReleaseVersion.parse('26.12.03.07')) < 0)
})

test('a same-day suffix sorts after the plain version', () => {
  assert.ok(ReleaseVersion.compare(ReleaseVersion.parse('26.12.03.07'), ReleaseVersion.parse('26.12.03.07-1')) < 0)
})

test('the publish files step passes for a four-part version with three-part packages', () => {
  assert.equal(Samples.runFilesStep({ version: '26.12.03.07', packageVersion: '26.12.307', manifest: '26.12.03.07' }), 0)
})

test('the publish files step passes for a same-day release', () => {
  assert.equal(Samples.runFilesStep({ version: '26.12.03.07-1', packageVersion: '26.12.307-1', manifest: '26.12.03.07-1' }), 0)
})

test('the publish files step refuses the old form as a new release', () => {
  assert.notEqual(Samples.runFilesStep({ version: '26.46.02', packageVersion: '26.46.02', manifest: '26.46.02' }), 0)
})

test('the publish files step refuses parts that name no real date', () => {
  assert.notEqual(Samples.runFilesStep({ version: '26.12.06.05', packageVersion: '26.12.605', manifest: '26.12.06.05' }), 0)
})

test('the publish files step refuses a package that is not the three-part form', () => {
  assert.notEqual(Samples.runFilesStep({ version: '26.12.03.07', packageVersion: '26.12.03.07', manifest: '26.12.03.07' }), 0)
})

test('the publish job checks that the changelog date gives the version', () => {
  const block = Samples.runBlock(Samples.workflow('publish.yml'), 'Validate tag, versions, changelog, and commit')
  assert.match(block, /release-version\.mjs from-date/)
})

test('the publish executable step passes for a version with the commit of the build', () => {
  assert.equal(Samples.runExecutableStep('26.12.03.07 (70ab225d67ce)', '26.12.03.07'), 0)
})

test('the publish executable step passes for a version without a commit', () => {
  assert.equal(Samples.runExecutableStep('26.12.03.07', '26.12.03.07'), 0)
})

test('the publish executable step refuses another version', () => {
  assert.notEqual(Samples.runExecutableStep('26.12.03.06 (70ab225d67ce)', '26.12.03.07'), 0)
})

test('the publish executable step refuses a same-day release of the version', () => {
  assert.notEqual(Samples.runExecutableStep('26.12.03.07-1 (70ab225d67ce)', '26.12.03.07'), 0)
})
