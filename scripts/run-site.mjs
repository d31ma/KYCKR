import { spawn } from 'node:child_process'
import { writeFileSync, mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { SiteArtifacts } from './site-artifacts.mjs'
import { KwyckrPin } from './kwyckr-pin.mjs'
import { SiteToolSettings } from './site-tool-settings.mjs'

class SiteCommand {
    static async run() {
        const [command, ...values] = process.argv.slice(2)
        SiteCommand.checkCommand(command)
        const settings = SiteToolSettings.read(values)
        const tool = SiteCommand.launcher(settings)
        const output = SiteCommand.outputArguments(settings.rest)
        const child = spawn(tool[0], [...tool.slice(1), command, ...output, ...settings.rest], {
            stdio: 'inherit',
            env: process.env
        })
        for (const signal of ['SIGINT', 'SIGTERM']) {
            process.on(signal, () => child.kill(signal))
        }
        child.once('error', (error) => { throw error })
        child.once('exit', (code) => SiteCommand.finish(tool, code))
    }

    /** @param {string | undefined} command */
    static checkCommand(command) {
        if (['bundle', 'preview'].includes(command)) return
        throw new Error('Usage: run-site.mjs <bundle|preview> [--yckr <file>] [--kw-path <file> --kw-commit <sha>] [options]')
    }

    /**
     * @param {{yckr: string, kwPath: string | undefined, kwCommit: string | undefined}} settings
     * @returns {string[]}
     */
    static launcher(settings) {
        if (settings.kwPath === undefined) return [settings.yckr, '--kw']
        KwyckrPin.checked(settings.kwCommit)
        return [settings.yckr, '--kw', '--kw-path', resolve(settings.kwPath)]
    }

    /** @param {string[]} values @returns {string[]} */
    static outputArguments(values) {
        const given = values.some((value) => value === '--out-dir' || value.startsWith('--out-dir='))
        return given ? [] : ['--out-dir', SiteArtifacts.web()]
    }

    /** @param {string[]} tool @param {number | null} code */
    static finish(tool, code) {
        if (code === 0) SiteCommand.recordTool(tool)
        process.exit(code ?? 1)
    }

    /** @param {string[]} tool */
    static recordTool(tool) {
        const record = SiteArtifacts.toolRecord()
        mkdirSync(dirname(record), { recursive: true })
        writeFileSync(record, `${JSON.stringify({ command: tool }, null, 2)}\n`)
    }
}

await SiteCommand.run()
