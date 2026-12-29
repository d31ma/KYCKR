import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, test } from 'node:test';

class ReleaseSite {
  static root = join(dirname(fileURLToPath(import.meta.url)), '../..');
  static script = 'scripts/release/site-package.mjs';
  static version = '26.12.05.01';
  static commit = 'a'.repeat(40);
  static zip = `kyckr-site-${ReleaseSite.version}.zip`;

  constructor() {
    this.project = mkdtempSync(join(tmpdir(), 'site-package-'));
    this.release = join(this.project, 'release');
    cpSync(join(ReleaseSite.root, ReleaseSite.script), join(this.project, ReleaseSite.script));
    mkdirSync(join(this.project, 'website/dist/web/docs'), { recursive: true });
    writeFileSync(join(this.project, 'website/dist/web/index.html'), '<h1>KYCKR</h1>');
    writeFileSync(join(this.project, 'website/dist/web/docs/index.html'), '<h1>Docs</h1>');
  }

  /** @param {string[]} values */
  package(values = ['website/dist/web', ReleaseSite.version, ReleaseSite.commit, 'release']) {
    return spawnSync('node', [ReleaseSite.script, ...values], { cwd: this.project, encoding: 'utf8' });
  }

  runReleaseStep() {
    const env = { ...process.env, VERSION: ReleaseSite.version, GITHUB_SHA: ReleaseSite.commit };
    return spawnSync('bash', ['-c', ReleaseSite.step('package').run], { cwd: this.project, encoding: 'utf8', env });
  }

  /** @returns {string} */
  checksum() {
    return createHash('sha256').update(readFileSync(join(this.release, ReleaseSite.zip))).digest('hex');
  }

  /** @param {string[]} values @returns {string} */
  unzip(values) {
    const [option, ...names] = values;
    return spawnSync('unzip', [option, join(this.release, ReleaseSite.zip), ...names], { encoding: 'utf8' }).stdout;
  }

  /** @returns {Record<string, any>} */
  static jobs() {
    return Bun.YAML.parse(readFileSync(join(ReleaseSite.root, '.github/workflows/publish.yml'), 'utf8')).jobs;
  }

  /** @param {string} id @returns {Record<string, any>} */
  static step(id) {
    return ReleaseSite.jobs().site.steps.find((/** @type {Record<string, any>} */ step) => step.id === id);
  }
}

describe('the website zip', () => {
  test('has its own name and a checksum file', () => {
    const site = new ReleaseSite();
    const result = site.package();
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `${ReleaseSite.zip}\n`);
    assert.equal(readFileSync(join(site.release, `${ReleaseSite.zip}.sha256`), 'utf8'), `${site.checksum()}  ${ReleaseSite.zip}\n`);
  });

  test('holds the site, its version and its commit', () => {
    const site = new ReleaseSite();
    site.package();
    assert.deepEqual(site.unzip(['-Z1']).trim().split('\n'), ['docs/index.html', 'index.html', 'site-version.json']);
    assert.equal(site.unzip(['-p', 'index.html']), '<h1>KYCKR</h1>');
    assert.deepEqual(JSON.parse(site.unzip(['-p', 'site-version.json'])), { version: ReleaseSite.version, commit: ReleaseSite.commit });
  });

  test('is the same when the same site is packaged twice', () => {
    const sites = [new ReleaseSite(), new ReleaseSite()];
    sites.forEach((site) => site.package());
    assert.equal(sites[0].checksum(), sites[1].checksum());
  });

  test('is not made without a built site', () => {
    const site = new ReleaseSite();
    const result = site.package(['website/dist/none', ReleaseSite.version, ReleaseSite.commit, 'release']);
    assert.equal(result.status, 1);
    assert.match(result.stderr, /website\/dist\/none has no index\.html; build the site first/);
    assert.equal(existsSync(site.release), false);
  });

  for (const values of [[], ['website/dist/web', '', ReleaseSite.commit, 'release']]) {
    test(`is not made with the arguments ${JSON.stringify(values)}`, () => {
      const site = new ReleaseSite();
      const result = site.package(values);
      assert.equal(result.status, 1);
      assert.match(result.stderr, /^usage: site-package\.mjs/);
      assert.equal(existsSync(site.release), false);
    });
  }
});

describe('the release workflow', () => {
  test('makes the zip of the version and the commit that it releases', () => {
    const site = new ReleaseSite();
    const result = site.runReleaseStep();
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(site.unzip(['-p', 'site-version.json'])), { version: ReleaseSite.version, commit: ReleaseSite.commit });
    assert.equal(ReleaseSite.step('package').env.VERSION, '${{ needs.validate.outputs.version }}');
  });

  test('refuses a VERSION file that has not the form YY.MM.WW.DD', () => {
    const check = ReleaseSite.jobs().validate.steps.find((/** @type {Record<string, any>} */ step) => step.run?.includes('release-version.mjs check'));
    assert.ok(check.run.includes('test "$(node scripts/release/release-version.mjs check "${version}")" = "${version}"'));
    assert.ok(ReleaseSite.jobs().site.needs.includes('validate'));
  });

  test('signs and checks the zip like every other release file', () => {
    const { site, 'stage-release': stage, 'verify-release': verify } = ReleaseSite.jobs();
    const download = stage.steps.find((/** @type {Record<string, any>} */ step) => step.with?.pattern);
    assert.deepEqual([site.steps.at(-1).with.name, site.steps.at(-1).with.path], ['release-site', 'release/*']);
    assert.equal(download.with.pattern, 'release-*');
    assert.deepEqual([stage.needs.includes('site'), verify.needs.includes('site')], [true, true]);
  });
});
