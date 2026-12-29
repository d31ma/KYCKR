import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export class SitePackage {
  static HELP = 'usage: site-package.mjs <site folder> <version> <commit> <release folder>';
  static ARGUMENT_COUNT = 4;
  static FIRST_PAGE = 'index.html';
  static VERSION_FILE = 'site-version.json';
  static FIXED_TIME = new Date('1980-01-01T00:00:00Z');
  static FILE_MODE = 0o644;

  /**
   * @param {string} site
   * @param {string} version
   * @param {string} commit
   */
  constructor(site, version, commit) {
    this.site = site;
    this.version = version;
    this.commit = commit;
  }

  /**
   * @param {string[]} argv
   * @returns {number}
   */
  static main(argv) {
    try {
      SitePackage.#fromArguments(argv);
      return 0;
    } catch (error) {
      process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
      return 1;
    }
  }

  /**
   * @param {string} release
   * @returns {string}
   */
  write(release) {
    this.#requireSite();
    this.#writeVersion();
    mkdirSync(release, { recursive: true });
    this.#zip(resolve(release, this.name()));
    this.#writeChecksum(release);
    return this.name();
  }

  /** @returns {string} */
  name() {
    return `kyckr-site-${this.version}.zip`;
  }

  /** @param {string[]} argv */
  static #fromArguments(argv) {
    if (argv.length !== SitePackage.ARGUMENT_COUNT || argv.includes('')) throw new Error(SitePackage.HELP);
    const [site, version, commit, release] = argv;
    process.stdout.write(`${new SitePackage(site, version, commit).write(release)}\n`);
  }

  #requireSite() {
    if (!existsSync(join(this.site, SitePackage.FIRST_PAGE))) throw new Error(`${this.site} has no ${SitePackage.FIRST_PAGE}; build the site first`);
  }

  #writeVersion() {
    const record = { version: this.version, commit: this.commit };
    writeFileSync(join(this.site, SitePackage.VERSION_FILE), `${JSON.stringify(record)}\n`);
  }

  /** @param {string} output */
  #zip(output) {
    const input = `${this.#files().join('\n')}\n`;
    const result = spawnSync('zip', ['-X', '-D', '-q', output, '-@'], { cwd: this.site, input, encoding: 'utf8', env: { ...process.env, TZ: 'UTC' } });
    if (result.status !== 0) throw new Error(`zip failed: ${result.error?.message ?? result.stderr}`);
  }

  /** @returns {string[]} */
  #files() {
    const entries = readdirSync(this.site, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile());
    return entries.map((entry) => this.#prepared(join(entry.parentPath, entry.name))).sort();
  }

  /**
   * @param {string} file
   * @returns {string}
   */
  #prepared(file) {
    chmodSync(file, SitePackage.FILE_MODE);
    utimesSync(file, SitePackage.FIXED_TIME, SitePackage.FIXED_TIME);
    return relative(this.site, file);
  }

  /** @param {string} release */
  #writeChecksum(release) {
    const sum = createHash('sha256').update(readFileSync(join(release, this.name()))).digest('hex');
    writeFileSync(join(release, `${this.name()}.sha256`), `${sum}  ${this.name()}\n`);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  process.exitCode = SitePackage.main(process.argv.slice(2));
}
