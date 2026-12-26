import { describe, expect, test } from 'bun:test'
import { KyckrServer } from '../scripts/kyckr-server.mjs'

class SentRequests {
  /** @type {{path: string, options: RequestInit}[]} */
  sent = []

  /** @type {import('../scripts/kyckr-server.mjs').ProbeRequest} */
  request = async (path, options = {}) => {
    this.sent.push({ path, options })
    return new Response('')
  }
}

describe('verify-snippets starts the backend tool on its own', () => {
  const server = new KyckrServer('/bin/kyckr', { path: '/keys/backend.key', secret: 'test-secret' })

  test('it serves a project with the key file and no option of the older program', () => {
    expect(server.serveArguments('/project')).toEqual(['serve', '/project', '--key-file', '/keys/backend.key'])
  })

  test('a server may start for two minutes, or for the seconds the setting gives', () => {
    expect([KyckrServer.readinessMilliseconds({}), KyckrServer.readinessMilliseconds({ KYCKR_SNIPPETS_READINESS_SECONDS: '900' })]).toEqual([120_000, 900_000])
  })

  test('every request carries the backend secret and keeps its own headers', async () => {
    const requests = new SentRequests()
    await server.withSecret(requests.request)('/orders', { method: 'POST', headers: { accept: 'application/json' } })
    expect(requests.sent).toEqual([
      { path: '/orders', options: { method: 'POST', headers: { accept: 'application/json', 'x-yckr-backend-secret': 'test-secret' } } },
    ])
  })

  test('the options that the recording reads do not get the secret', async () => {
    const options = { headers: { accept: 'application/json' } }
    await server.withSecret(new SentRequests().request)('/orders', options)
    expect(options).toEqual({ headers: { accept: 'application/json' } })
  })
})
