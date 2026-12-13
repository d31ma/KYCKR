import { describe, expect, test } from 'bun:test'
import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { SiteArtifacts } from '../../scripts/site-artifacts.mjs'

class SiteToolTest {
  static fullCommit = /^[0-9a-f]{40}$/
}

describe('the site is built with the pinned tool', () => {
  test('the tool is pinned to a full develop commit', async () => {
    const pin = JSON.parse(await readFile(new URL('../kwyckr-pin.json', import.meta.url), 'utf8'))
    expect(pin.branch).toBe('develop')
    expect(SiteToolTest.fullCommit.test(pin.commit)).toBe(true)
  })

  test('the tests use the tool that built the site', async () => {
    const folder = await mkdtemp(join(tmpdir(), 'site-tool-'))
    await mkdir(join(folder, 'dist'))
    await writeFile(SiteArtifacts.toolRecord(folder), JSON.stringify({ command: ['/tools/yckr', '--kw', '--kw-path', '/tools/site-tool'] }))
    expect(SiteArtifacts.tool(folder)).toEqual(['/tools/yckr', '--kw', '--kw-path', '/tools/site-tool'])
    await rm(folder, { recursive: true, force: true })
  })

  test('the tests ask for a site build when no tool is recorded', async () => {
    const folder = await mkdtemp(join(tmpdir(), 'site-tool-'))
    expect(() => SiteArtifacts.tool(folder)).toThrow('Build the site first')
    await rm(folder, { recursive: true, force: true })
  })
})
