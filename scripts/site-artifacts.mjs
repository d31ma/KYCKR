import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

export class SiteArtifacts {
    static web(project = process.cwd()) {
        return resolve(project, 'dist', 'web')
    }

    static toolRecord(project = process.cwd()) {
        return resolve(project, 'dist', 'site-tool.json')
    }

    static tool(project = process.cwd()) {
        const record = SiteArtifacts.toolRecord(project)
        try {
            return JSON.parse(readFileSync(record, 'utf8')).binary
        } catch {
            throw new Error(`Build the site first: bun run bundle -- --kwyckr <path to kwyckr> (no ${record})`)
        }
    }
}
