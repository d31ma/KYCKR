import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, test } from 'node:test';
import { SiteTools } from './install-site-tools.mjs';

class SiteToolsFixture {
  static root = join(dirname(fileURLToPath(import.meta.url)), '../..');
  static files = ['Cargo.lock', 'website/kwyckr-pin.json'];
  static folder = join(tmpdir(), 'site-tools');
  static fullCommit = /^[0-9a-f]{40}$/;

  constructor() {
    /** @type {string[][]} */
    this.calls = [];
    this.project = mkdtempSync(join(tmpdir(), 'install-site-tools-'));
    mkdirSync(join(this.project, 'website'));
    mkdirSync(join(this.project, 'scripts'));
    SiteToolsFixture.files.forEach((name) => copyFileSync(join(SiteToolsFixture.root, name), join(this.project, name)));
  }

  install() {
    new SiteTools(this.project, (command, values) => this.calls.push([command, ...values])).install(SiteToolsFixture.folder);
  }

  /** @returns {Record<string, string>} */
  settings() {
    return JSON.parse(readFileSync(join(this.project, 'scripts/site-tools.local.json'), 'utf8'));
  }

  /** @returns {Record<string, string>} */
  pin() {
    return JSON.parse(readFileSync(join(this.project, 'website/kwyckr-pin.json'), 'utf8'));
  }

  /** @param {string} text */
  writeLock(text) {
    writeFileSync(join(this.project, 'Cargo.lock'), text);
  }

  /** @param {string} digit @returns {string} */
  static source(digit) {
    const commit = digit.repeat(40);
    return `source = "git+https://github.com/d31ma/YCKR?rev=${commit}#${commit}"\n`;
  }
}

describe('the tools that build the site', () => {
  test('are built from the two pinned commits', () => {
    const fixture = new SiteToolsFixture();
    fixture.install();
    const pin = fixture.pin();
    const [launcher, tool] = fixture.calls;
    assert.equal(fixture.calls.length, 2);
    assert.deepEqual(launcher.slice(0, 5), ['cargo', 'install', '--locked', '--git', 'https://github.com/d31ma/YCKR']);
    assert.match(launcher[6], SiteToolsFixture.fullCommit);
    assert.ok(readFileSync(join(SiteToolsFixture.root, 'Cargo.lock'), 'utf8').includes(`#${launcher[6]}"`));
    assert.deepEqual(tool, ['cargo', 'install', '--locked', '--git', pin.repository, '--rev', pin.commit, '--root', SiteToolsFixture.folder, '--bin', pin.binary, pin.package]);
  });

  test('are saved for the site build', () => {
    const fixture = new SiteToolsFixture();
    fixture.install();
    const pin = fixture.pin();
    assert.deepEqual(fixture.settings(), {
      yckr: join(SiteToolsFixture.folder, 'bin', 'yckr'),
      kwPath: join(SiteToolsFixture.folder, 'bin', pin.binary),
      kwCommit: pin.commit,
    });
  });

  test('are refused when Cargo.lock names two launcher commits', () => {
    const fixture = new SiteToolsFixture();
    fixture.writeLock(SiteToolsFixture.source('a') + SiteToolsFixture.source('b'));
    assert.throws(() => fixture.install(), /Cargo\.lock names 2 YCKR commits, not one/);
    assert.deepEqual(fixture.calls, []);
  });

  test('are refused when Cargo.lock names no launcher commit', () => {
    const fixture = new SiteToolsFixture();
    fixture.writeLock('version = 4\n');
    assert.throws(() => fixture.install(), /Cargo\.lock names 0 YCKR commits, not one/);
  });
});
