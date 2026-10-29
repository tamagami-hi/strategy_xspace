import { describe, expect, it, vi } from 'vitest'
import { ApiError, getJson } from '../../src/api/client'

function respond(body: string, status: number, contentType = 'application/json') {
  const fetch = vi.fn(
    async () => new Response(body, { status, headers: { 'Content-Type': contentType } }),
  )
  vi.stubGlobal('fetch', fetch)
  return fetch
}

async function failure(path: string): Promise<unknown> {
  return getJson(path).then(
    () => {
      throw new Error(`${path} succeeded`)
    },
    (error: unknown) => error,
  )
}

describe('getJson', () => {
  it('returns the JSON body of a 200, asked of the same origin', async () => {
    const fetch = respond(JSON.stringify({ status: 'ok' }), 200)
    await expect(getJson('/health')).resolves.toEqual({ status: 'ok' })
    expect(fetch).toHaveBeenCalledWith(
      '/health',
      expect.objectContaining({ credentials: 'same-origin' }),
    )
  })

  it('raises an ApiError carrying the envelope code on a 500', async () => {
    respond(
      JSON.stringify({
        error: { code: 'internal', message: 'the request failed', request_id: '01JB' },
      }),
      500,
    )
    const error = await failure('/api/v1/runs')
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ status: 500, code: 'internal', message: 'the request failed' })
  })

  it('raises an ApiError with no code when the error body is not JSON', async () => {
    respond('<html>502 Bad Gateway</html>', 502, 'text/html')
    const error = await failure('/health')
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ status: 502, code: null })
  })
})
