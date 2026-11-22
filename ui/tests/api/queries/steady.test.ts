import { describe, expect, it } from 'vitest'
import { ApiError, mayRetry } from '../../../src/api/client'
import { isFirstRead } from '../../../src/api/queries/firstRead'
import { keptFor } from '../../../src/api/queries/kept'

describe('keptFor', () => {
  it("keeps the shown data while the same subject's next key is read, and never another subject's", () => {
    const shown = { metrics: 'of the base view' }
    expect(keptFor('r1')(shown, { queryKey: ['runs', 'r1', 'metrics', 'base'] })).toBe(shown)
    expect(keptFor('r2')(shown, { queryKey: ['runs', 'r1', 'metrics', 'base'] })).toBeUndefined()
    expect(keptFor('r1')(undefined, undefined)).toBeUndefined()
  })
})

describe('isFirstRead', () => {
  it('is true only while a query is read for the first time, never while a failed one is read again or a disabled one waits', () => {
    expect(isFirstRead({ isLoading: true, isFetched: false })).toBe(true)
    expect(isFirstRead({ isLoading: true, isFetched: true })).toBe(false)
    expect(isFirstRead({ isLoading: false, isFetched: false })).toBe(false)
  })
})

describe('mayRetry', () => {
  it('reads again after a lost answer, a server error or too many requests, and never after a refusal', () => {
    expect(mayRetry(0, new TypeError('Failed to fetch'))).toBe(true)
    expect(mayRetry(1, new ApiError(503, null, 'unavailable'))).toBe(true)
    expect(mayRetry(0, new ApiError(429, 'rate_limited', 'too many requests'))).toBe(true)
    expect(mayRetry(2, new ApiError(429, 'rate_limited', 'too many requests'))).toBe(false)
    expect(mayRetry(0, new ApiError(401, 'session_expired', 'no session'))).toBe(false)
    expect(mayRetry(0, new ApiError(404, 'not_found', 'not found'))).toBe(false)
  })
})
