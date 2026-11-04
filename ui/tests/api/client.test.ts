import { describe, expect, it, vi } from 'vitest'
import { ApiError, getJson, sendFile, sendJson } from '../../src/api/client'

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

describe('sendJson', () => {
  it('sends the method, the CSRF header and the body, and reads the answer', async () => {
    const fetch = vi.fn(async () => Response.json({ id: 1 }, { status: 201 }))
    vi.stubGlobal('fetch', fetch)
    expect(await sendJson('POST', '/api/v1/x', 'token', { a: 1 })).toEqual({ id: 1 })
    expect(fetch).toHaveBeenCalledWith('/api/v1/x', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SSP-CSRF': 'token' },
      body: '{"a":1}',
    })
  })
  it('answers nothing for a 204 and raises the envelope with its details on a refusal', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(null, { status: 204 })))
    expect(await sendJson('DELETE', '/api/v1/x/1', 'token')).toBeUndefined()
    const refusal = { error: { code: 'validation_failed', message: 'refused', details: [{ path: 'a', problem: 'b' }] } }
    vi.stubGlobal('fetch', vi.fn(async () => Response.json(refusal, { status: 400 })))
    const error = await sendJson('POST', '/api/v1/x', 'token', {}).catch((caught: unknown) => caught)
    expect(error).toBeInstanceOf(ApiError)
    expect(error).toMatchObject({ status: 400, code: 'validation_failed', details: [{ path: 'a', problem: 'b' }] })
  })
})

describe('sendFile', () => {
  it('posts the file as it is, with the CSRF header and no JSON around it', async () => {
    const fetch = respond(JSON.stringify({ inserted: 1 }), 200)
    const file = new File(['a,b\n'], 'fo_mktlots.csv', { type: 'text/csv' })
    await expect(sendFile('/import', 'the-csrf', file)).resolves.toEqual({ inserted: 1 })
    expect(fetch).toHaveBeenCalledWith(
      '/import',
      expect.objectContaining({
        method: 'POST',
        credentials: 'same-origin',
        headers: { Accept: 'application/json', 'Content-Type': 'text/csv', 'X-SSP-CSRF': 'the-csrf' },
        body: file,
      }),
    )
  })

  it('throws the ApiError of a refusal, with its details', async () => {
    respond(JSON.stringify({ error: { code: 'too_large', message: 'the CSV body exceeds 1 MiB' } }), 413)
    const refused = await sendFile('/import', 'the-csrf', new File([], 'x')).catch((error: unknown) => error)
    expect(refused).toBeInstanceOf(ApiError)
    expect(refused).toMatchObject({ status: 413, code: 'too_large', message: 'the CSV body exceeds 1 MiB' })
  })
})
