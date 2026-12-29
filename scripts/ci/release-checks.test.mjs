import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, test } from 'node:test';

class ReleaseChecks {
  static root = join(dirname(fileURLToPath(import.meta.url)), '../..');
  static testFile = /\bscripts\/\S+\.test\.mjs\b/;
  static variable = /\bvars\.(\w+)/g;
  static letters = /[a-z]+/g;
  static retiredWords = [['t', 'y'], ['fy', 'lo'], ['tach', 'yon'], ['dy', 'ckr'], ['t', 'ac'], ['y', 'on']].map((parts) => parts.join(''));

  /** @param {string} name @returns {string} */
  static read(name) {
    return readFileSync(join(ReleaseChecks.root, name), 'utf8');
  }

  /** @returns {Record<string, any>} */
  static workflow() {
    return Bun.YAML.parse(ReleaseChecks.read('.github/workflows/rust-ci.yml'));
  }

  /** @returns {string[]} */
  static lightTests() {
    const { scripts } = JSON.parse(ReleaseChecks.read('package.json'));
    return Object.keys(scripts).filter((name) => ReleaseChecks.testFile.test(scripts[name]));
  }

  /** @returns {string[]} */
  static commands() {
    const steps = ReleaseChecks.workflow().jobs['release-checks']?.steps ?? [];
    return steps.map((/** @type {Record<string, any>} */ step) => step.run);
  }

  /** @param {string} text @returns {string[]} */
  static retiredWordsIn(text) {
    const words = text.toLowerCase().match(ReleaseChecks.letters) ?? [];
    return words.filter((word) => ReleaseChecks.retiredWords.includes(word));
  }

  /** @returns {Set<string>} */
  static variables() {
    const found = ReleaseChecks.read('.github/workflows/rust-ci.yml').matchAll(ReleaseChecks.variable);
    return new Set([...found].map(([, name]) => name));
  }
}

describe('the release checks on GitHub', () => {
  test('package.json has light tests', () => {
    assert.ok(ReleaseChecks.lightTests().length > 0);
  });

  for (const name of ReleaseChecks.lightTests()) {
    test(`the release-checks job runs ${name}`, () => {
      assert.ok(ReleaseChecks.commands().includes(`bun run ${name}`));
    });
  }

  test('the job starts for the same events as the policy job', () => {
    const { jobs } = ReleaseChecks.workflow();
    assert.equal(jobs['release-checks']?.if, jobs['rewrite-policy'].if.replace(',rewrite-policy,', ',release-checks,'));
  });
});

describe('the current names', () => {
  test('package.json holds no retired name', () => {
    assert.deepEqual(ReleaseChecks.retiredWordsIn(ReleaseChecks.read('package.json')), []);
  });

  test('bun.lock names the same package as package.json', () => {
    const { name } = JSON.parse(ReleaseChecks.read('package.json'));
    assert.ok(ReleaseChecks.read('bun.lock').includes(`"name": "${name}",`));
  });

  test('one variable turns the self-hosted runners on', () => {
    assert.deepEqual([...ReleaseChecks.variables()], ['KYCKR_SELF_HOSTED']);
  });

  test('a retired name is found', () => {
    const [first] = ReleaseChecks.retiredWords;
    assert.deepEqual(ReleaseChecks.retiredWordsIn(`type install-${first} ${first.toUpperCase()}_HOME`), [first, first]);
  });
});
