use super::started_job_language::StartedJobLanguage;

pub(super) struct Javascript;

impl Javascript {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "js",
        program: ("node", "--version"),
        model: (
            "server/models/Copy.js",
            r"/**
 * @typedef {Object} Copy
 * @property {string} title
 */
export {}
",
        ),
        worker: r#"import { appendFileSync } from 'node:fs'

@Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
export class Handler {
  /** @returns {Copy | null} */
  @StartsJob("copy")
  static POST() {
    appendFileSync('__RUNS__', 'run\n')
    return __ANSWER__
  }
}
"#,
        copy: "{ title: 'night copy' }",
        nothing: "null",
        job: r#"@Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
export class Handler {
  /**
   * @param {Copy} copied
   * @returns {Promise<Copy>}
   */
  static async POST(copied) {
    await new Promise((done) => setTimeout(done, __SECONDS__000))
    return copied
  }
}
"#,
        fails: r#"@Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
export class Handler {
  static POST() {
    throw new Error('the source is away')
  }
}
"#,
        saves_error_text: false,
    };
}
