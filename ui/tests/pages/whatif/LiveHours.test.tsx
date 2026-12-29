import { act, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { replayStore } from '../../../src/replay/replayStore'
import { LIVE, WAITING, at } from '../../whatif/live/statuses'
import { changes } from '../admin/serve'
import { names, settle } from './desk'
import { dataLine, startLive, visitLive } from './liveDesk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({ PARTS: [] }))

const EARLY = 'Live data opens at 09:15.'
const NIGHT = { ...WAITING, now_ts: at('03:26') }

beforeEach(() => {
  localStorage.clear()
  replayStore.drop()
})

afterEach(() => {
  vi.useRealTimers()
})

function choice(name: string) {
  return within(dataLine()).getByRole('button', { name })
}

function isChosen(name: string) {
  return choice(name).getAttribute('aria-pressed') === 'true'
}

function shutSwitch() {
  return [choice('Live data').getAttribute('aria-disabled'), choice('Live data').getAttribute('title')]
}

describe('the hours of a session', () => {
  it('keep live data shut in the night before it, with the reason beside it, though the server waits for its token', async () => {
    const { sent, router } = visitLive(NIGHT, { path: '/what-if' })
    expect(await screen.findByText(EARLY)).toBeInTheDocument()
    expect(shutSwitch()).toEqual(['true', EARLY])
    expect(screen.queryByText(/token/)).not.toBeInTheDocument()
    await userEvent.click(choice('Live data'))
    await settle()
    expect([changes(sent), router.state.location.search]).toEqual([[], {}])
  })

  it('open it by themselves, by the clock of the server and before it is asked again', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const { sent } = visitLive({ ...WAITING, now_ts: at('09:14:50') }, { path: '/what-if' })
    expect(await screen.findByText(EARLY)).toBeInTheDocument()
    const asked = () => sent.filter(({ path }) => path === '/api/v1/live/status').length
    const before = asked()
    await act(() => vi.advanceTimersByTimeAsync(8_000))
    expect(screen.getByText(EARLY)).toBeInTheDocument()
    await act(() => vi.advanceTimersByTimeAsync(2_500))
    expect(screen.queryByText(EARLY)).not.toBeInTheDocument()
    expect([shutSwitch(), asked()]).toEqual([['false', "Today's market as it runs"], before])
  })

  it('shut it by themselves at the close, and leave the picture that stands', async () => {
    const { tell } = await startLive({ ...LIVE, now_ts: at('15:29:50') })
    expect(isChosen('Live data')).toBe(true)
    vi.useFakeTimers({ shouldAdvanceTime: true })
    await tell({ ...LIVE, now_ts: at('15:29:58') })
    await act(() => vi.advanceTimersByTimeAsync(3_000))
    expect(screen.getByText('The market closed at 15:30. Live data is shut for today.')).toBeInTheDocument()
    expect([isChosen('Historical data'), shutSwitch()[0]]).toEqual([true, 'true'])
    expect(names()).toHaveLength(3)
  })

  it('leave a page that asks for live data before them on historical data, and take it there when they come', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    visitLive({ ...WAITING, now_ts: at('09:14:58') })
    expect(await screen.findByText(EARLY)).toBeInTheDocument()
    expect(await screen.findByRole('combobox', { name: 'Day' })).toBeInTheDocument()
    expect(isChosen('Historical data')).toBe(true)
    await act(() => vi.advanceTimersByTimeAsync(2_500))
    expect(isChosen('Live data')).toBe(true)
    expect(screen.queryByRole('combobox', { name: 'Day' })).not.toBeInTheDocument()
  })
})
