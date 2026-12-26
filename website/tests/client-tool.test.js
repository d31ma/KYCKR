import { describe, expect, test } from 'bun:test'
import { fileURLToPath } from 'node:url'
import { ClientTool } from '../scripts/client-tool.mjs'

describe('verify-snippets checks client examples only with a client tool', () => {
  test('no setting means no client tool', () => {
    expect(ClientTool.find({})).toBeUndefined()
  })

  test('the setting names the client tool', () => {
    const file = fileURLToPath(import.meta.url)
    expect(ClientTool.find({ KYCKR_SNIPPETS_CLIENT_TOOL: file })).toBe(file)
  })

  test('a path that does not exist is an error', () => {
    expect(() => ClientTool.find({ KYCKR_SNIPPETS_CLIENT_TOOL: '/no/such/tool' })).toThrow('KYCKR_SNIPPETS_CLIENT_TOOL does not exist')
  })
})
