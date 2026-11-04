import { describe, expect, it, vi } from 'vitest'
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
    openStream('/api/v1/jobs/stream', {}, failed)
    FakeEventSource.opened[0].fail()
    expect(failed).toHaveBeenCalledOnce()
  })

  it('does not read a dropped connection as the server saying error', () => {
    const said = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/replays/r1/stream', { error: said }, failed)
    expect(() => FakeEventSource.opened[0].fail()).not.toThrow()
    expect(said).not.toHaveBeenCalled()
    expect(failed).toHaveBeenCalledOnce()
  })

  it('does not call the server saying error a dropped connection', () => {
    const said = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/replays/r1/stream', { error: said }, failed)
    FakeEventSource.opened[0].send('error', { error: { code: 'market_open' } })
    expect(said).toHaveBeenCalledWith({ error: { code: 'market_open' } })
    expect(failed).not.toHaveBeenCalled()
  })

  it('treats a frame it cannot read as a failure, and keeps listening', () => {
    const job = vi.fn()
    const failed = vi.fn()
    openStream('/api/v1/jobs/stream', { job }, failed)
    const [source] = FakeEventSource.opened
    expect(() => source.sendText('job', '{not json')).not.toThrow()
    expect(job).not.toHaveBeenCalled()
    expect(failed).toHaveBeenCalledOnce()
    source.send('job', { job_id: 'j2' })
    expect(job).toHaveBeenCalledWith({ job_id: 'j2' })
  })
})
