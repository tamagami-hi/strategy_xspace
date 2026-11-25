import { afterEach, describe, expect, it, vi } from 'vitest'
import { openStream } from '../../src/api/sse'
import { FakeEventSource } from '../support/fakeEventSource'

describe('openStream', () => {
  it('hands each named event its parsed data and closes on the returned call', () => {
    const job = vi.fn()
    const close = openStream('/api/v1/jobs/stream', { job })
    const [source] = FakeEventSource.opened
    source.send('job', { job_id: 'j1' })
    expect(source.url).toBe('/api/v1/jobs/stream')
    expect(job).toHaveBeenCalledWith({ job_id: 'j1' })
    close()
    expect(source.closed).toBe(true)
  })

  it('reports a dropped connection', () => {
    const failed = vi.fn()
    openStream('/api/v1/jobs/stream', {}, { onFailure: failed })
    FakeEventSource.opened[0].fail()
    expect(failed).toHaveBeenCalledOnce()
  })

  it('does not read a dropped connection as the server saying error', () => {
    const said = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/replays/r1/stream', { error: said }, { onFailure: failed })
    expect(() => FakeEventSource.opened[0].fail()).not.toThrow()
    expect(said).not.toHaveBeenCalled()
    expect(failed).toHaveBeenCalledOnce()
  })

  it('does not call the server saying error a dropped connection', () => {
    const said = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/replays/r1/stream', { error: said }, { onFailure: failed })
    FakeEventSource.opened[0].send('error', { error: { code: 'market_open' } })
    expect(said).toHaveBeenCalledWith({ error: { code: 'market_open' } })
    expect(failed).not.toHaveBeenCalled()
  })

  it('treats a frame it cannot read as a failure, and keeps listening', () => {
    const job = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/jobs/stream', { job }, { onFailure: failed })
    const [source] = FakeEventSource.opened
    expect(() => source.sendText('job', '{not json')).not.toThrow()
    expect(job).not.toHaveBeenCalled()
    expect(failed).toHaveBeenCalledOnce()
    source.send('job', { job_id: 'j2' })
    expect(job).toHaveBeenCalledWith({ job_id: 'j2' })
  })

  describe('after a refusal', () => {
    afterEach(() => {
      vi.useRealTimers()
    })

    it('asks again, waiting longer each time, up to a minute', () => {
      vi.useFakeTimers()
      const job = vi.fn()
      openStream('/api/v1/jobs/stream', { job }, { again: true })
      for (const wait of [5_000, 10_000, 20_000, 40_000, 60_000, 60_000]) {
        const before = FakeEventSource.opened.length
        FakeEventSource.opened[before - 1].refuse()
        vi.advanceTimersByTime(wait - 1)
        expect(FakeEventSource.opened).toHaveLength(before)
        vi.advanceTimersByTime(1)
        expect(FakeEventSource.opened).toHaveLength(before + 1)
      }
      FakeEventSource.opened[FakeEventSource.opened.length - 1].send('job', { job_id: 'j1' })
      expect(job).toHaveBeenCalledWith({ job_id: 'j1' })
    })

    it('starts from the shortest wait again once it has opened', () => {
      vi.useFakeTimers()
      openStream('/api/v1/jobs/stream', {}, { again: true })
      FakeEventSource.opened[0].refuse()
      vi.advanceTimersByTime(5_000)
      FakeEventSource.opened[1].refuse()
      vi.advanceTimersByTime(10_000)
      FakeEventSource.opened[2].onopen?.()
      FakeEventSource.opened[2].refuse()
      vi.advanceTimersByTime(5_000)
      expect(FakeEventSource.opened).toHaveLength(4)
    })

    it('leaves a dropped connection to the browser, which reconnects itself', () => {
      vi.useFakeTimers()
      openStream('/api/v1/jobs/stream', {}, { again: true })
      FakeEventSource.opened[0].fail()
      vi.advanceTimersByTime(60_000)
      expect(FakeEventSource.opened).toHaveLength(1)
    })

    it('does not ask again unless it was told to, nor once it is closed', () => {
      vi.useFakeTimers()
      openStream('/api/v1/replays/r1/stream', {})
      FakeEventSource.opened[0].refuse()
      const close = openStream('/api/v1/jobs/stream', {}, { again: true })
      FakeEventSource.opened[1].refuse()
      close()
      vi.advanceTimersByTime(60_000)
      expect(FakeEventSource.opened).toHaveLength(2)
    })
  })
})
