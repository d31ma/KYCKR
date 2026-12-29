import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { delimiter, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, test } from 'node:test'

class InstallScript {
  static ROOT = fileURLToPath(new URL('../../', import.meta.url))
  static PROGRAM = 'program kyckr\n'
  static EXECUTABLE_MODE = 0o755
  static LOCAL_CURL = '#!/bin/sh\nprintf \'%s\\n\' "$2" >> addresses\ncp "release/${2##*/}" "$4" 2>/dev/null || exit 22\n'
  static OTHER_ADDRESS = 'https://download.invalid/kyckr'
  static SYSTEMS = [
    { system: 'Linux', processor: 'x86_64', asset: 'kyckr-linux-x64' },
    { system: 'Linux', processor: 'aarch64', asset: 'kyckr-linux-arm64' },
    { system: 'Darwin', processor: 'x86_64', asset: 'kyckr-macos-x64' },
    { system: 'Darwin', processor: 'arm64', asset: 'kyckr-macos-arm64' },
  ]

  /** @param {string} name @returns {string} */
  static read(name) {
    return readFileSync(join(InstallScript.ROOT, name), 'utf8')
  }

  /** @returns {string} */
  static releaseAddress() {
    return `https://github.com/d31ma/KYCKR/releases/download/v${InstallScript.read('VERSION').trim()}`
  }

  /** @param {string} system @param {string} processor @returns {string} */
  static folder(system, processor) {
    const folder = mkdtempSync(join(tmpdir(), 'install-script-'))
    for (const name of ['release', 'installed', 'tools']) mkdirSync(join(folder, name))
    const answer = `#!/bin/sh\ncase "$1" in -s) echo ${system} ;; *) echo ${processor} ;; esac\n`
    InstallScript.addTool(folder, 'uname', answer)
    InstallScript.addTool(folder, 'curl', InstallScript.LOCAL_CURL)
    writeFileSync(join(folder, 'addresses'), '')
    return folder
  }

  /** @param {string} folder @param {string} name @param {string} text */
  static addTool(folder, name, text) {
    writeFileSync(join(folder, 'tools', name), text, { mode: InstallScript.EXECUTABLE_MODE })
  }

  /** @param {string} folder @param {Record<string, string>} [settings] */
  static run(folder, settings = {}) {
    return spawnSync('sh', [join(InstallScript.ROOT, 'install.sh')], {
      cwd: folder,
      encoding: 'utf8',
      env: {
        HOME: folder,
        TMPDIR: folder,
        PATH: `${join(folder, 'tools')}${delimiter}${process.env.PATH}`,
        KYCKR_INSTALL_DIR: join(folder, 'installed'),
        ...settings,
      },
    })
  }

  /** @param {string} listed */
  static installed(listed) {
    const folder = InstallScript.folder('Linux', 'x86_64')
    writeFileSync(join(folder, 'release/kyckr-linux-x64'), InstallScript.PROGRAM)
    writeFileSync(join(folder, 'release/SHA256SUMS'), listed)
    const answer = InstallScript.run(folder)
    return { ...answer, folder: join(folder, 'installed') }
  }

  /** @returns {string} */
  static checksum() {
    return createHash('sha256').update(InstallScript.PROGRAM).digest('hex')
  }

  /** @param {string} folder @returns {string[]} */
  static addresses(folder) {
    return readFileSync(join(folder, 'addresses'), 'utf8').trim().split('\n')
  }
}

describe('install.sh', () => {
  test('installs the program as kyckr and leaves no other file', () => {
    const answer = InstallScript.installed(`${InstallScript.checksum()}  kyckr-linux-x64\n`)
    assert.equal(answer.status, 0, answer.stderr)
    assert.deepEqual(readdirSync(answer.folder), ['kyckr'])
    assert.equal(readFileSync(join(answer.folder, 'kyckr'), 'utf8'), InstallScript.PROGRAM)
    assert.equal(statSync(join(answer.folder, 'kyckr')).mode & 0o777, InstallScript.EXECUTABLE_MODE)
  })

  test('names the installed program in its messages', () => {
    const answer = InstallScript.installed(`${InstallScript.checksum()}  kyckr-linux-x64\n`)
    assert.ok(answer.stdout.includes(`Installed kyckr to ${answer.folder}/kyckr\n`), answer.stdout)
    assert.ok(answer.stdout.includes("Run 'kyckr --help' to get started."), answer.stdout)
  })

  test('installs nothing when the checksum is another one', () => {
    const answer = InstallScript.installed(`${'0'.repeat(64)}  kyckr-linux-x64\n`)
    assert.equal(answer.status, 1)
    assert.match(answer.stderr, /Checksum mismatch for kyckr-linux-x64/)
    assert.deepEqual(readdirSync(answer.folder), [])
  })

  test('installs nothing when the release lists no checksum', () => {
    const answer = InstallScript.installed(`${InstallScript.checksum()}  kyckr-linux-arm64\n`)
    assert.equal(answer.status, 1)
    assert.match(answer.stderr, /No checksum published for kyckr-linux-x64/)
    assert.deepEqual(readdirSync(answer.folder), [])
  })

  test('downloads from the address in KYCKR_BASE_URL', () => {
    const folder = InstallScript.folder('Linux', 'x86_64')
    assert.notEqual(InstallScript.run(folder, { KYCKR_BASE_URL: InstallScript.OTHER_ADDRESS }).status, 0)
    assert.deepEqual(InstallScript.addresses(folder), [`${InstallScript.OTHER_ADDRESS}/kyckr-linux-x64`])
  })

  for (const { system, processor, asset } of InstallScript.SYSTEMS) {
    test(`downloads ${asset} of the version in VERSION on ${system} ${processor}`, () => {
      const folder = InstallScript.folder(system, processor)
      assert.notEqual(InstallScript.run(folder).status, 0)
      assert.deepEqual(InstallScript.addresses(folder), [`${InstallScript.releaseAddress()}/${asset}`])
      assert.ok(InstallScript.read('.github/workflows/publish.yml').includes(`asset: ${asset}\n`))
    })
  }
})

describe('install.ps1', () => {
  test('downloads the Windows programs of the version in VERSION and installs kyckr.exe', () => {
    const script = InstallScript.read('install.ps1')
    const address = InstallScript.releaseAddress().replace('d31ma/KYCKR', '$repo')
    for (const text of ["$repo = 'd31ma/KYCKR'", `"${address}"`, '"kyckr-windows-$Architecture.exe"', "Join-Path $dest 'kyckr.exe'"]) {
      assert.ok(script.includes(text), text)
    }
  })
})

describe('the release guide', () => {
  test('says where each installer is', () => {
    const guide = InstallScript.read('docs/RELEASE_ENGINEERING.md')
    for (const name of ['install.sh', 'install.ps1']) {
      assert.ok(guide.includes(`https://raw.githubusercontent.com/d31ma/KYCKR/v<version>/${name}`), name)
    }
    assert.ok(!guide.includes('has no installer'))
  })
})
