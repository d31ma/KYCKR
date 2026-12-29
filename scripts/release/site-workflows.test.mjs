import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, test } from 'node:test';

class SiteWorkflows {
  static root = join(dirname(fileURLToPath(import.meta.url)), '../..');
  static version = '26.12.05.01';
  static zip = `kyckr-site-${SiteWorkflows.version}.zip`;
  static scripts = ['scripts/release/release-version.mjs', 'scripts/release/site-deploy.mjs'];
  static identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'tag.gpgsign=false'];

  /** @param {string} name @returns {string} */
  static read(name) {
    return readFileSync(join(SiteWorkflows.root, name), 'utf8');
  }

  /** @param {string} name @returns {Record<string, any>} */
  static workflow(name) {
    return Bun.YAML.parse(SiteWorkflows.read(`.github/workflows/${name}`));
  }

  /** @param {string} name @param {string} job @param {string} id @returns {Record<string, any>} */
  static step(name, job, id) {
    const { steps } = SiteWorkflows.workflow(name).jobs[job];
    return steps.find((/** @type {Record<string, any>} */ step) => step.id === id);
  }

  /** @param {string} prefix @returns {string} */
  static folder(prefix) {
    return mkdtempSync(join(tmpdir(), prefix));
  }

  /** @param {string} project */
  static copyScripts(project) {
    SiteWorkflows.scripts.forEach((name) => cpSync(join(SiteWorkflows.root, name), join(project, name)));
  }

  /** @param {string} project @param {string[]} values @returns {string} */
  static git(project, values) {
    const result = spawnSync('git', [...SiteWorkflows.identity, ...values], { cwd: project, encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  }

  /** @param {string} project @returns {string} */
  static commit(project) {
    SiteWorkflows.git(project, ['init', '--quiet']);
    SiteWorkflows.git(project, ['add', '.']);
    SiteWorkflows.git(project, ['commit', '--quiet', '--message', 'release']);
    return SiteWorkflows.git(project, ['rev-parse', 'HEAD']);
  }

  /** @param {string} script @param {string} project @param {Record<string, string>} env */
  static bash(script, project, env) {
    return spawnSync('bash', ['-c', script], { cwd: project, encoding: 'utf8', env: { ...process.env, ...env } });
  }
}

class ReleasedSite {
  static fakeDownload = `#!/bin/sh
echo "$*" > "$GH_CALL"
printf 'site' > "site/$ZIP"
printf '%s  %s\\n' "$ZIP_SHA256" "$ZIP" > "site/$ZIP.sha256"
`;
  static checksum = '5b8a4d8b4cb7a03a18ccd48ac6b1b9ac5a7ab3a9c4a37ae6b17a3f2ec3a4a6c1';

  constructor() {
    this.project = SiteWorkflows.folder('site-release-');
    this.programs = SiteWorkflows.folder('site-programs-');
    this.call = join(this.programs, 'gh-call');
    this.output = join(this.programs, 'output');
    SiteWorkflows.copyScripts(this.project);
    this.commit = SiteWorkflows.commit(this.project);
    SiteWorkflows.git(this.project, ['tag', '--annotate', '--message', 'release', `v${SiteWorkflows.version}`]);
    SiteWorkflows.git(this.project, ['remote', 'add', 'origin', this.project]);
    writeFileSync(join(this.programs, 'gh'), ReleasedSite.fakeDownload);
    chmodSync(join(this.programs, 'gh'), 0o755);
  }

  /** @param {string} version @param {string} [sha256] */
  resolve(version, sha256 = ReleasedSite.siteChecksum()) {
    writeFileSync(this.output, '');
    const result = SiteWorkflows.bash(SiteWorkflows.step('site-deploy.yml', 'resolve', 'release').run, this.project, {
      PATH: `${this.programs}${delimiter}${process.env.PATH}`,
      VERSION: version,
      ACTION: 'deploy',
      ZIP: SiteWorkflows.zip,
      ZIP_SHA256: sha256,
      GH_CALL: this.call,
      GITHUB_OUTPUT: this.output,
      GITHUB_REPOSITORY: 'owner/repository',
    });
    return { ...result, output: readFileSync(this.output, 'utf8') };
  }

  /** @returns {string} */
  static siteChecksum() {
    return new Bun.CryptoHasher('sha256').update('site').digest('hex');
  }
}

class PackagedSite {
  constructor() {
    this.project = SiteWorkflows.folder('site-package-');
    SiteWorkflows.copyScripts(this.project);
    this.commit = SiteWorkflows.commit(this.project);
    mkdirSync(join(this.project, 'website/dist/web'), { recursive: true });
    writeFileSync(join(this.project, 'website/dist/web/index.html'), '<h1>KYCKR</h1>');
  }

  package() {
    return SiteWorkflows.bash(SiteWorkflows.step('publish.yml', 'site', 'package').run, this.project, { VERSION: SiteWorkflows.version });
  }

  /** @param {string} name @returns {string} */
  zipFile(name) {
    return spawnSync('unzip', ['-p', join(this.project, 'release', SiteWorkflows.zip), name], { encoding: 'utf8' }).stdout;
  }
}

describe('the website zip of a release', () => {
  test('has its own name, a checksum file and the version of the release', () => {
    const site = new PackagedSite();
    const result = site.package();
    assert.equal(result.status, 0, result.stderr);
    const zip = readFileSync(join(site.project, 'release', SiteWorkflows.zip));
    const sum = new Bun.CryptoHasher('sha256').update(zip).digest('hex');
    assert.equal(readFileSync(join(site.project, 'release', `${SiteWorkflows.zip}.sha256`), 'utf8'), `${sum}  ${SiteWorkflows.zip}\n`);
    assert.deepEqual(JSON.parse(site.zipFile('site-version.json')), { version: SiteWorkflows.version, commit: site.commit });
    assert.equal(site.zipFile('index.html'), '<h1>KYCKR</h1>');
  });

  test('takes its version from the checked VERSION file', () => {
    const { env } = SiteWorkflows.step('publish.yml', 'site', 'package');
    assert.equal(env.VERSION, '${{ needs.validate.outputs.version }}');
  });

  test('is one of the files that the release signs and checks', () => {
    const { jobs } = SiteWorkflows.workflow('publish.yml');
    const upload = jobs.site.steps.at(-1);
    const download = jobs['stage-release'].steps.find((/** @type {Record<string, any>} */ step) => step.with?.pattern);
    assert.equal(upload.with.name, 'release-site');
    assert.equal(download.with.pattern, 'release-*');
    assert.ok(jobs['stage-release'].needs.includes('site'));
    assert.ok(jobs['verify-release'].needs.includes('site'));
  });
});

describe('the start of a website deployment', () => {
  test('is only by hand, for a deployment and for a rollback', () => {
    const { on } = SiteWorkflows.workflow('site-deploy.yml');
    assert.deepEqual(Object.keys(on), ['workflow_dispatch']);
    const { action, version } = on.workflow_dispatch.inputs;
    assert.deepEqual(Object.keys(on.workflow_dispatch.inputs), ['action', 'version']);
    assert.deepEqual([action.required, action.type, action.options], [true, 'choice', ['deploy', 'rollback']]);
    assert.deepEqual([version.required, version.type], [true, 'string']);
  });

  test('is not in the release workflow', () => {
    const publish = SiteWorkflows.read('.github/workflows/publish.yml');
    ['site-deploy.yml', 'gh workflow run', 'aws-actions', 'site-production'].forEach((name) => assert.ok(!publish.includes(name), name));
  });

  test('checks the host before it reads the release', () => {
    const [check, release] = SiteWorkflows.workflow('site-deploy.yml').jobs.resolve.steps.slice(-3);
    assert.equal(check.run, 'bun scripts/release/site-deploy.mjs check-host "$CONFIG"');
    assert.equal(release.id, 'release');
  });

  test('waits for staging for a deployment and not for a rollback', () => {
    const { steps } = SiteWorkflows.workflow('site-deploy.yml').jobs['deploy-production'];
    const wait = steps.find((/** @type {Record<string, any>} */ step) => step.run?.includes('wait-staging'));
    assert.equal(wait.if, "needs.resolve.outputs.action == 'deploy'");
  });

  test('uses the address of the site configuration', () => {
    const { domain } = JSON.parse(SiteWorkflows.read('.github/site-deploy.json'));
    const { origin } = JSON.parse(SiteWorkflows.read('website/client/manifest.json')).tac;
    const { url } = SiteWorkflows.workflow('site-deploy.yml').jobs['deploy-production'].environment;
    assert.deepEqual([`https://${domain}`, url], [origin, origin]);
  });
});

describe('the released website zip', () => {
  test('is the one of the version that the person names', () => {
    const site = new ReleasedSite();
    const result = site.resolve(SiteWorkflows.version);
    assert.equal(result.status, 0, result.stderr);
    const call = `release download v${SiteWorkflows.version} --repo owner/repository --dir site --pattern ${SiteWorkflows.zip} --pattern ${SiteWorkflows.zip}.sha256\n`;
    assert.equal(readFileSync(site.call, 'utf8'), call);
    assert.equal(result.output, `action=deploy\nversion=${SiteWorkflows.version}\nsha256=${ReleasedSite.siteChecksum()}\ncommit=${site.commit}\n`);
  });

  test('is not deployed when the release tag does not exist', () => {
    const site = new ReleasedSite();
    const result = site.resolve('26.12.05.02');
    assert.equal(result.status, 1);
    assert.ok(result.stdout.includes('::error::Release tag v26.12.05.02 does not exist.'));
    assert.deepEqual([result.output, existsSync(site.call)], ['', false]);
  });

  for (const version of ['', '26.12.501', '26.46.02', 'v26.12.05.01', '26.13.05.01']) {
    test(`is not deployed for the version "${version}"`, () => {
      const site = new ReleasedSite();
      const result = site.resolve(version);
      assert.equal(result.status, 1);
      assert.ok(result.stdout.includes(`::error::"${version}" is not a release version of the form YY.MM.WW.DD.`));
      assert.deepEqual([result.output, existsSync(site.call)], ['', false]);
    });
  }

  test('is not deployed when its checksum differs', () => {
    const site = new ReleasedSite();
    const result = site.resolve(SiteWorkflows.version, ReleasedSite.checksum);
    assert.notEqual(result.status, 0);
    assert.equal(result.output, '');
  });
});
