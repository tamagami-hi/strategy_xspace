import { describe, expect, it } from 'vitest'
import { ApiError } from '../../../src/api/client'
import { analysisPollMs } from '../../../src/api/queries/analyses'
import type { AnalysisDetail } from '../../../src/api/types/analyses'

const POLL_MS = 2_000

function read(status: string) {
  return { data: { status } as AnalysisDetail, error: null }
}

function failed(error: Error) {
  return { data: undefined, error }
}

function refused(status: number) {
  return failed(new ApiError(status, null, 'the read failed'))
}

describe('how often an analysis is read', () => {
  it('keeps reading one that has not ended', () => {
    expect(['queued', 'claimed', 'running'].map((status) => analysisPollMs(read(status)))).toEqual([POLL_MS, POLL_MS, POLL_MS])
  })

  it('stops at one that has ended, however it ended', () => {
    expect(['done', 'failed', 'cancelled'].map((status) => analysisPollMs(read(status)))).toEqual([false, false, false])
  })

  it('waits for the first read to answer', () => {
    expect(analysisPollMs({ data: undefined, error: null })).toBe(false)
  })

  it('reads again after a failed first read that may pass', () => {
    expect(analysisPollMs(refused(500))).toBe(POLL_MS)
    expect(analysisPollMs(refused(429))).toBe(POLL_MS)
    expect(analysisPollMs(failed(new TypeError('the network failed')))).toBe(POLL_MS)
  })

  it('stops after a refusal that will not pass', () => {
    expect(analysisPollMs(refused(403))).toBe(false)
    expect(analysisPollMs(refused(404))).toBe(false)
  })
})
