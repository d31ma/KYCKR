import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { FyloStaging } from '../scripts/fylo-staging.mjs'

class StorageExample {
  static toolSource = new URL('../../crates/kyckr-storage/src/storage/fylo/storage_program.rs', import.meta.url)
  static files = [{ name: 'server/application.json', code: '{"datasource":{"driver":"byckr","url":"/data"}}' }]
  static otherFiles = [{ name: 'server/application.json', code: '{"datasource":{"driver":"sqlite","url":"sqlite://data.db"}}' }]

  /**
   * @param {string[]} installed
   * @returns {(name: string) => Promise<boolean>}
   */
  static machineWith(installed) {
    return async name => installed.includes(name)
  }

  /** @returns {string[]} */
  static namesOfTheTool() {
    const list = readFileSync(StorageExample.toolSource, 'utf8').match(/const NAMES: .* = (\[.*\]);/)
    return JSON.parse(list?.[1] ?? '[]')
  }
}

describe('the site check looks for the storage program that the tool starts', () => {
  test('it knows the names of the tool, in the order of the tool', () => {
    expect(FyloStaging.programNames).toEqual(StorageExample.namesOfTheTool())
  })

  test('a machine with only the current program can run the example', async () => {
    const tools = await FyloStaging.tools(StorageExample.files, StorageExample.machineWith(['byckr']))
    expect(tools).toEqual(['byckr'])
  })

  test('the current program is chosen when both are installed', async () => {
    const tools = await FyloStaging.tools(StorageExample.files, StorageExample.machineWith(['fylo', 'byckr']))
    expect(tools).toEqual(['byckr'])
  })

  test('a machine with only the old program can still run the example', async () => {
    const tools = await FyloStaging.tools(StorageExample.files, StorageExample.machineWith(['fylo']))
    expect(tools).toEqual(['fylo'])
  })

  test('the current program is named as missing when none is installed', async () => {
    const tools = await FyloStaging.tools(StorageExample.files, StorageExample.machineWith([]))
    expect(tools).toEqual(['byckr'])
  })

  test('an example with another data source needs no storage program', async () => {
    const tools = await FyloStaging.tools(StorageExample.otherFiles, StorageExample.machineWith(['byckr']))
    expect(tools).toEqual([])
  })
})
