import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { chmod, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir, userInfo } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as delay } from 'node:timers/promises'
import { parseArgs } from 'node:util'

export class KyckrSmoke {
    static BINARY_FLAG = 'binary'
    static VERSION_FLAG = 'version'
    static SECRET_HEADER = 'x-tachyon-backend-secret'
    static ROUTE = '/script-items'
    static EXPECTED_BODY = '["javascript"]'
    static READY_PATTERN = /ready at (127\.0\.0\.1:\d+)/
    static ALLOWED_STATUS = 200
    static REFUSED_STATUS = 403
    static SECRET_BYTES = 32
    static OWNER_ONLY_MODE = 0o600
    static COMMAND_LIMIT_MS = 30_000
    static READY_LIMIT_MS = 120_000
    static STOP_LIMIT_MS = 30_000
    static WINDOWS = 'win32'

    /** @param {string[]} argv */
    static async run(argv) {
        const options = KyckrSmoke.#options(argv)
        KyckrSmoke.#checkVersion(options.binary, options.version)
        await KyckrSmoke.#inTemporaryFolder(folder => KyckrSmoke.#checkServe(options.binary, folder))
        console.log(`kyckr smoke passed: ${options.binary} ${options.version}`)
    }

    /**
     * @param {string[]} argv
     * @returns {{ binary: string, version: string }}
     */
    static #options(argv) {
        const { values } = parseArgs({
            args: argv,
            options: {
                [KyckrSmoke.BINARY_FLAG]: { type: 'string' },
                [KyckrSmoke.VERSION_FLAG]: { type: 'string' },
            },
            strict: true,
        })
        return {
            binary: resolve(KyckrSmoke.#required(values[KyckrSmoke.BINARY_FLAG], KyckrSmoke.BINARY_FLAG)),
            version: KyckrSmoke.#required(values[KyckrSmoke.VERSION_FLAG], KyckrSmoke.VERSION_FLAG),
        }
    }

    /**
     * @param {string | boolean | undefined} value
     * @param {string} flag
     * @returns {string}
     */
    static #required(value, flag) {
        if (typeof value !== 'string' || value === '') {
            throw new Error(`kyckr-smoke needs --${flag} <value>`)
        }
        return value
    }

    /**
     * @param {string} binary
     * @param {string} version
     */
    static #checkVersion(binary, version) {
        const result = spawnSync(binary, [`--${KyckrSmoke.VERSION_FLAG}`], {
            encoding: 'utf8',
            timeout: KyckrSmoke.COMMAND_LIMIT_MS,
        })
        assert.equal(result.status, 0, `${binary} --version failed: ${result.error ?? result.stderr}`)
        assert.equal(result.stdout.trim(), version)
        console.log(`kyckr --version: ${version}`)
    }

    /**
     * @param {(folder: string) => Promise<void>} work
     */
    static async #inTemporaryFolder(work) {
        const folder = await mkdtemp(join(tmpdir(), 'kyckr-smoke-'))
        try {
            await work(folder)
        } finally {
            await rm(folder, { recursive: true, force: true })
        }
    }

    /**
     * @param {string} binary
     * @param {string} folder
     */
    static async #checkServe(binary, folder) {
        const project = await KyckrSmoke.#writeProject(folder)
        const secret = randomBytes(KyckrSmoke.SECRET_BYTES).toString('base64url')
        const keyFile = await KyckrSmoke.#writeKeyFile(folder, secret)
        const server = KyckrSmoke.#startServer(binary, project, keyFile)
        try {
            const origin = await KyckrSmoke.#readyOrigin(server)
            await KyckrSmoke.#checkRoute(origin, secret)
        } finally {
            await KyckrSmoke.#stop(server)
        }
    }

    /**
     * @param {string} folder
     * @returns {Promise<string>}
     */
    static async #writeProject(folder) {
        const project = join(folder, 'project')
        const controllers = join(project, 'server', 'controllers')
        await mkdir(controllers, { recursive: true })
        await writeFile(join(controllers, 'ScriptItemsController.js'), KyckrSmoke.#controllerText())
        return project
    }

    /** @returns {string} */
    static #controllerText() {
        return [
            `@RequestRoute('${KyckrSmoke.ROUTE}')`,
            '@Public',
            'export class ScriptItemsController {',
            '  /** @returns {string[]} */',
            '  @GetRoute',
            '  getItems() {',
            `    return ${KyckrSmoke.EXPECTED_BODY}`,
            '  }',
            '}',
            '',
        ].join('\n')
    }

    /**
     * @param {string} folder
     * @param {string} secret
     * @returns {Promise<string>}
     */
    static async #writeKeyFile(folder, secret) {
        const keyFile = join(folder, 'backend.key')
        await writeFile(keyFile, `${secret}\n`, { mode: KyckrSmoke.OWNER_ONLY_MODE })
        await chmod(keyFile, KyckrSmoke.OWNER_ONLY_MODE)
        KyckrSmoke.#limitToOwnerOnWindows(keyFile)
        return keyFile
    }

    /** @param {string} keyFile */
    static #limitToOwnerOnWindows(keyFile) {
        if (process.platform !== KyckrSmoke.WINDOWS) {
            return
        }
        const user = userInfo().username
        KyckrSmoke.#icacls(keyFile, ['/setowner', user])
        KyckrSmoke.#icacls(keyFile, ['/inheritance:r', '/grant:r', `${user}:R`])
    }

    /**
     * @param {string} path
     * @param {string[]} settings
     */
    static #icacls(path, settings) {
        const result = spawnSync('icacls', [path, ...settings], {
            encoding: 'utf8',
            timeout: KyckrSmoke.COMMAND_LIMIT_MS,
        })
        assert.equal(result.status, 0, `icacls ${settings.join(' ')} failed: ${result.error ?? result.stdout}`)
    }

    /**
     * @param {string} binary
     * @param {string} project
     * @param {string} keyFile
     */
    static #startServer(binary, project, keyFile) {
        const server = spawn(binary, ['serve', project, '--key-file', keyFile], {
            stdio: ['ignore', 'pipe', 'pipe'],
        })
        server.stdout.pipe(process.stdout)
        server.stderr.pipe(process.stderr)
        return server
    }

    /**
     * @param {import('node:child_process').ChildProcessByStdio<null, import('node:stream').Readable, import('node:stream').Readable>} server
     * @returns {Promise<string>}
     */
    static #readyOrigin(server) {
        return Promise.race([
            KyckrSmoke.#readyLine(server.stdout),
            KyckrSmoke.#readyLine(server.stderr),
            KyckrSmoke.#exitBeforeReady(server),
            KyckrSmoke.#readyDeadline(),
        ])
    }

    /**
     * @param {import('node:stream').Readable} stream
     * @returns {Promise<string>}
     */
    static #readyLine(stream) {
        return new Promise(found => {
            createInterface({ input: stream }).on('line', line => KyckrSmoke.#reportReady(line, found))
        })
    }

    /**
     * @param {string} line
     * @param {(origin: string) => void} found
     */
    static #reportReady(line, found) {
        const match = KyckrSmoke.READY_PATTERN.exec(line)
        if (match) {
            found(`http://${match[1]}`)
        }
    }

    /**
     * @param {import('node:child_process').ChildProcess} server
     * @returns {Promise<never>}
     */
    static async #exitBeforeReady(server) {
        const [code, signal] = await once(server, 'exit')
        throw new Error(`kyckr serve stopped before it was ready (code ${code}, signal ${signal})`)
    }

    /** @returns {Promise<never>} */
    static async #readyDeadline() {
        await delay(KyckrSmoke.READY_LIMIT_MS, undefined, { ref: false })
        throw new Error(`kyckr serve was not ready within ${KyckrSmoke.READY_LIMIT_MS} ms`)
    }

    /**
     * @param {string} origin
     * @param {string} secret
     */
    static async #checkRoute(origin, secret) {
        const address = `${origin}${KyckrSmoke.ROUTE}`
        const allowed = await fetch(address, { headers: { [KyckrSmoke.SECRET_HEADER]: secret } })
        assert.equal(allowed.status, KyckrSmoke.ALLOWED_STATUS, 'the backend secret must open the route')
        assert.equal(await allowed.text(), KyckrSmoke.EXPECTED_BODY)
        const refused = await fetch(address)
        assert.equal(refused.status, KyckrSmoke.REFUSED_STATUS, 'a request without the backend secret must be refused')
        await refused.arrayBuffer()
        console.log(`kyckr serve: ${KyckrSmoke.ALLOWED_STATUS} with the secret, ${KyckrSmoke.REFUSED_STATUS} without it`)
    }

    /** @param {import('node:child_process').ChildProcess} server */
    static async #stop(server) {
        if (server.exitCode !== null || server.signalCode !== null) {
            return
        }
        const exited = once(server, 'exit')
        server.kill('SIGINT')
        await Promise.race([exited, KyckrSmoke.#stopDeadline(server)])
    }

    /** @param {import('node:child_process').ChildProcess} server */
    static async #stopDeadline(server) {
        await delay(KyckrSmoke.STOP_LIMIT_MS, undefined, { ref: false })
        server.kill('SIGKILL')
        throw new Error(`kyckr serve did not stop within ${KyckrSmoke.STOP_LIMIT_MS} ms`)
    }
}

await KyckrSmoke.run(process.argv.slice(2))
