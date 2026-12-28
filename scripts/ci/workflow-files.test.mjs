import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, test } from 'node:test';

class WorkflowFiles {
  static folder = join(dirname(fileURLToPath(import.meta.url)), '../../.github/workflows');
  static ending = /\.ya?ml$/;
  static eventsKey = 'on';

  /** @returns {string[]} */
  static names() {
    return readdirSync(WorkflowFiles.folder).filter((name) => WorkflowFiles.ending.test(name));
  }

  /** @param {string} name @returns {string} */
  static read(name) {
    return readFileSync(join(WorkflowFiles.folder, name), 'utf8');
  }

  /** @param {string} text @returns {string[]} */
  static emptyKeys(text) {
    const { [WorkflowFiles.eventsKey]: _events, ...checked } = Bun.YAML.parse(text);
    return WorkflowFiles.emptyPaths(checked, []);
  }

  /** @param {unknown} value @param {string[]} path @returns {string[]} */
  static emptyPaths(value, path) {
    if (value === null) return [path.join('.')];
    return WorkflowFiles.children(value).flatMap(([key, child]) => WorkflowFiles.emptyPaths(child, [...path, key]));
  }

  /** @param {unknown} value @returns {[string, unknown][]} */
  static children(value) {
    return typeof value === 'object' ? Object.entries(Object(value)) : [];
  }
}

describe('workflow files', () => {
  test('the folder holds workflow files', () => {
    assert.ok(WorkflowFiles.names().length > 0);
  });

  for (const name of WorkflowFiles.names()) {
    test(`${name} has no key without a value`, () => {
      assert.deepEqual(WorkflowFiles.emptyKeys(WorkflowFiles.read(name)), []);
    });
  }

  test('an empty job environment is found', () => {
    const text = 'on:\n  workflow_call:\njobs:\n  build:\n    env:\n\n    steps:\n      - run: make\n';
    assert.deepEqual(WorkflowFiles.emptyKeys(text), ['jobs.build.env']);
  });

  test('an empty step setting is found', () => {
    const text = 'on: push\njobs:\n  build:\n    steps:\n      - run: make\n        env:\n';
    assert.deepEqual(WorkflowFiles.emptyKeys(text), ['jobs.build.steps.0.env']);
  });

  test('an event without settings is accepted', () => {
    const text = 'on:\n  workflow_call:\n  pull_request:\njobs:\n  build:\n    steps:\n      - run: make\n';
    assert.deepEqual(WorkflowFiles.emptyKeys(text), []);
  });
});
