import { readFileSync } from 'node:fs'

export class KwyckrPin {
    static PIN = JSON.parse(readFileSync(new URL('../website/kwyckr-pin.json', import.meta.url), 'utf8'))

    /**
     * @param {string | undefined} commit
     * @returns {string}
     */
    static checked(commit) {
        if (commit === KwyckrPin.PIN.commit) return commit
        throw new Error(
            `The KYCKR site pins the site tool at commit ${KwyckrPin.PIN.commit}; the local build says it is ${commit ?? 'no commit'}. ` +
                'Build the tool from the pinned commit and pass --kw-commit with that commit.'
        )
    }
}
