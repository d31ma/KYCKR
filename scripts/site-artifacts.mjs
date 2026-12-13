import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

export class SiteArtifacts {
    static web(project = process.cwd()) {
        return resolve(project, 'dist', 'web')
    }

    static toolRecord(project = process.cwd()) {
        return resolve(project, 'dist', 'site-tool.json')
    }

    /** @param {string} [project] @returns {string[]} */
    static tool(project = process.cwd()) {
        const record = SiteArtifacts.toolRecord(project)
        try {
            return JSON.parse(readFileSync(record, 'utf8')).command
        } catch {
            throw new Error(`Build the site first: bun run bundle -- --yckr <file> --kw-path <file> --kw-commit <sha> (no ${record})`)
        }
    }
}
