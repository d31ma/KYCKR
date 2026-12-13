import { spawn } from 'node:child_process'
import { writeFileSync, mkdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { SiteArtifacts } from './site-artifacts.mjs'

class SiteCommand {
    static TOOL_FLAG = '--kwyckr'

    static async run() {
        const [command, ...arguments_] = process.argv.slice(2)
        SiteCommand.checkCommand(command)
        const tool = SiteCommand.tool(arguments_)
        const rest = SiteCommand.withoutToolFlag(arguments_)
        const output = SiteCommand.outputArguments(rest)
        const child = spawn(tool, [command, ...output, ...rest], { stdio: 'inherit', env: process.env })
        for (const signal of ['SIGINT', 'SIGTERM']) {
            process.on(signal, () => child.kill(signal))
        }
        child.once('error', (error) => { throw error })
        child.once('exit', (code) => SiteCommand.finish(tool, code))
    }

    /** @param {string | undefined} command */
    static checkCommand(command) {
        if (['bundle', 'preview'].includes(command)) return
        throw new Error('Usage: run-site.mjs <bundle|preview> --kwyckr <path to kwyckr> [options]')
    }

    /** @param {string[]} arguments_ @returns {string} */
    static tool(arguments_) {
        const position = arguments_.indexOf(SiteCommand.TOOL_FLAG)
        if (position < 0 || !arguments_[position + 1]) throw new Error('Give the site tool: --kwyckr <path to kwyckr>')
        return resolve(arguments_[position + 1])
    }

    /** @param {string[]} arguments_ @returns {string[]} */
    static withoutToolFlag(arguments_) {
        const position = arguments_.indexOf(SiteCommand.TOOL_FLAG)
        return [...arguments_.slice(0, position), ...arguments_.slice(position + 2)]
    }

    /** @param {string[]} arguments_ @returns {string[]} */
    static outputArguments(arguments_) {
        const given = arguments_.some((value) => value === '--out-dir' || value.startsWith('--out-dir='))
        return given ? [] : ['--out-dir', SiteArtifacts.web()]
    }

    /** @param {string} tool @param {number | null} code */
    static finish(tool, code) {
        if (code === 0) SiteCommand.recordTool(tool)
        process.exit(code ?? 1)
    }

    /** @param {string} tool */
    static recordTool(tool) {
        const record = SiteArtifacts.toolRecord()
        mkdirSync(dirname(record), { recursive: true })
        writeFileSync(record, `${JSON.stringify({ binary: tool }, null, 2)}\n`)
    }
}

await SiteCommand.run()
