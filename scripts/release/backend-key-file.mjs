import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { chmod, writeFile } from 'node:fs/promises'
import { userInfo } from 'node:os'
import { join } from 'node:path'

/** @typedef {{ path: string, secret: string }} BackendKey */

export class BackendKeyFile {
    static SECRET_HEADER = 'x-tachyon-backend-secret'
    static FILE_NAME = 'backend.key'
    static SECRET_BYTES = 32
    static OWNER_ONLY_MODE = 0o600
    static COMMAND_LIMIT_MS = 30_000
    static WINDOWS = 'win32'

    /**
     * @param {string} folder
     * @returns {Promise<BackendKey>}
     */
    static async write(folder) {
        const secret = randomBytes(BackendKeyFile.SECRET_BYTES).toString('base64url')
        const path = join(folder, BackendKeyFile.FILE_NAME)
        await writeFile(path, `${secret}\n`, { mode: BackendKeyFile.OWNER_ONLY_MODE })
        await chmod(path, BackendKeyFile.OWNER_ONLY_MODE)
        BackendKeyFile.#limitToOwnerOnWindows(path)
        return { path, secret }
    }

    /**
     * @param {string} secret
     * @returns {Record<string, string>}
     */
    static headers(secret) {
        return { [BackendKeyFile.SECRET_HEADER]: secret }
    }

    /** @param {string} path */
    static #limitToOwnerOnWindows(path) {
        if (process.platform !== BackendKeyFile.WINDOWS) {
            return
        }
        const user = userInfo().username
        BackendKeyFile.#icacls(path, ['/setowner', user])
        BackendKeyFile.#icacls(path, ['/inheritance:r', '/grant:r', `${user}:R`])
    }

    /**
     * @param {string} path
     * @param {string[]} settings
     */
    static #icacls(path, settings) {
        const result = spawnSync('icacls', [path, ...settings], {
            encoding: 'utf8',
            timeout: BackendKeyFile.COMMAND_LIMIT_MS,
        })
        assert.equal(result.status, 0, `icacls ${settings.join(' ')} failed: ${result.error ?? result.stdout}`)
    }
}
