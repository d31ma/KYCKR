import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

/**
 * @typedef {{ repository: string, commit: string, package: string, binary: string }} Pin
 * @typedef {(command: string, values: string[]) => void} Runner
 */
export class SiteTools {
  static usage = 'Usage: node scripts/ci/install-site-tools.mjs <folder>';
  static launcher = { repository: 'https://github.com/d31ma/YCKR', package: 'yckr', binary: 'yckr' };
  static launcherSource = /"git\+https:\/\/github\.com\/d31ma\/YCKR\?rev=[0-9a-f]{40}#([0-9a-f]{40})"/g;
  static lockFile = 'Cargo.lock';
  static pinFile = 'website/kwyckr-pin.json';
  static settingsFile = 'scripts/site-tools.local.json';

  /**
   * @param {string} project
   * @param {Runner} run
   */
  constructor(project, run) {
    this.project = project;
    this.run = run;
  }

  /** @param {string} folder */
  install(folder) {
    const launcher = this.#launcherPin();
    const tool = this.#toolPin();
    this.#build(launcher, folder);
    this.#build(tool, folder);
    this.#save({ yckr: join(folder, 'bin', launcher.binary), kwPath: join(folder, 'bin', tool.binary), kwCommit: tool.commit });
  }

  /** @returns {Pin} */
  #launcherPin() {
    const commits = new Set([...this.#read(SiteTools.lockFile).matchAll(SiteTools.launcherSource)].map(([, commit]) => commit));
    return { ...SiteTools.launcher, commit: SiteTools.#onlyCommit([...commits]) };
  }

  /** @returns {Pin} */
  #toolPin() {
    return JSON.parse(this.#read(SiteTools.pinFile));
  }

  /**
   * @param {string} name
   * @returns {string}
   */
  #read(name) {
    return readFileSync(join(this.project, name), 'utf8');
  }

  /**
   * @param {Pin} pin
   * @param {string} folder
   */
  #build(pin, folder) {
    this.run('cargo', ['install', '--locked', '--git', pin.repository, '--rev', pin.commit, '--root', folder, '--bin', pin.binary, pin.package]);
  }

  /** @param {Record<string, string>} settings */
  #save(settings) {
    writeFileSync(join(this.project, SiteTools.settingsFile), `${JSON.stringify(settings, null, 2)}\n`);
  }

  /**
   * @param {string[]} commits
   * @returns {string}
   */
  static #onlyCommit(commits) {
    if (commits.length !== 1) throw new Error(`${SiteTools.lockFile} names ${commits.length} YCKR commits, not one`);
    return commits[0];
  }

  /** @param {string[]} argumentsList */
  static main([folder]) {
    if (!folder) throw new Error(SiteTools.usage);
    const project = join(dirname(fileURLToPath(import.meta.url)), '../..');
    const tools = new SiteTools(project, (command, values) => execFileSync(command, values, { stdio: 'inherit' }));
    tools.install(resolve(folder));
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) SiteTools.main(process.argv.slice(2));
