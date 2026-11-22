import { afterEach, describe, expect, it, vi } from 'vitest'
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

function limited(seconds: string) {
  const body = { error: { code: 'rate_limited', message: 'this session has reached 20 requests a second with a burst of 40' } }
  return Response.json(body, { status: 429, headers: { 'Retry-After': seconds } })
}

describe("a write the session's limit refused", () => {
  afterEach(() => vi.useRealTimers())

  it('is sent again after its Retry-After, since the limit answered before anything ran', async () => {
    vi.useFakeTimers()
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(limited('1'))
      .mockResolvedValueOnce(Response.json({ ok: true }, { status: 200 }))
    vi.stubGlobal('fetch', fetch)
    const sent = sendJson('POST', '/api/v1/replays/r1/control', 'token', { action: 'play' })
    await vi.advanceTimersByTimeAsync(999)
    expect(fetch).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    await expect(sent).resolves.toEqual({ ok: true })
    expect(fetch).toHaveBeenCalledTimes(2)
  })

  it('is sent twice more at most, then raises the refusal', async () => {
    vi.useFakeTimers()
    const fetch = vi.fn(async () => limited('1'))
    vi.stubGlobal('fetch', fetch)
    const sent = sendJson('POST', '/api/v1/x', 'token', {}).catch((caught: unknown) => caught)
    await vi.advanceTimersByTimeAsync(5_000)
    expect(await sent).toMatchObject({ status: 429, code: 'rate_limited' })
    expect(fetch).toHaveBeenCalledTimes(3)
  })

  it('is not sent again for a wait longer than two seconds, nor on any other refusal', async () => {
    const long = vi.fn(async () => limited('30'))
    vi.stubGlobal('fetch', long)
    expect(await sendJson('POST', '/api/v1/runs', 'token', {}).catch((caught: unknown) => caught)).toMatchObject({ status: 429 })
    expect(long).toHaveBeenCalledTimes(1)
    for (const status of [409, 422, 500, 503]) {
      const refused = vi.fn(async () => Response.json({ error: { code: 'x', message: 'no' } }, { status }))
      vi.stubGlobal('fetch', refused)
      expect(await sendJson('POST', '/api/v1/x', 'token', {}).catch((caught: unknown) => caught)).toMatchObject({ status })
      expect(refused).toHaveBeenCalledTimes(1)
    }
  })

  it('applies to a file sent as well', async () => {
    vi.useFakeTimers()
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(limited('0'))
      .mockResolvedValueOnce(Response.json({ inserted: 1 }, { status: 200 }))
    vi.stubGlobal('fetch', fetch)
    const sent = sendFile('/import', 'the-csrf', new File(['a,b\n'], 'fo_mktlots.csv', { type: 'text/csv' }))
    await vi.advanceTimersByTimeAsync(0)
    await expect(sent).resolves.toEqual({ inserted: 1 })
    expect(fetch).toHaveBeenCalledTimes(2)
  })
})
