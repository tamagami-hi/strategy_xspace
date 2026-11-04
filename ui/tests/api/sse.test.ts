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
})
