import { act, fireEvent, renderHook, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { NOTICE_MS, useFading } from '../../src/replay/Afloat'
import { json } from '../pages/admin/serve'
import { at, state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { DAY, PATH, changeTheDay, controls, openedReply, pressWatch, replayRoutes, sender, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const ENDED = { summary: { net_pnl: { value: 12_345, n: 1, unit: 'paise' } } }
const CLOSED_FIRST = `The earlier replay of ${DAY}, NIFTY, was closed first.`
const REFUSED = 'The browser did not allow full screen'
const SAID = 'a notice'

function strip() {
  return screen.getByRole('group', { name: 'The day watched' })
}

function overTheCharts(found: HTMLElement) {
  const chart = screen.getByRole('region', { name: 'Chart 1' })
  const controls = screen.getByRole('region', { name: 'Controls' })
  const afterTheChart = chart.compareDocumentPosition(found) & Node.DOCUMENT_POSITION_FOLLOWING
  const beforeTheControls = found.compareDocumentPosition(controls) & Node.DOCUMENT_POSITION_FOLLOWING
  return Boolean(afterTheChart && beforeTheControls) && !strip().contains(found)
}

function seekTo(ts: number) {
  const slider = screen.getByRole('slider', { name: 'Seek' })
  fireEvent.change(slider, { target: { value: String(ts) } })
  fireEvent.pointerUp(slider)
}

function ended() {
  return screen.queryByRole('status', { name: 'End of the day' })
}

async function watchedTwice() {
  let opened = 0
  const routes = replayRoutes({
    'POST /api/v1/replays': () => {
      opened += 1
      return Response.json(openedReply(`r${opened}`), { status: 201 })
    },
    'GET /api/v1/replays/r2': json(state(0, { playing: false })),
  })
  await watch(PATH, routes)
  await changeTheDay()
  await pressWatch()
  return screen.findByText(CLOSED_FIRST)
}

describe('what floats over the charts of a watched day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('puts the end of the day over the charts, never in the strip above them', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['end', ENDED])
    const summary = screen.getByRole('status', { name: 'End of the day' })
    expect(summary).toHaveTextContent('Net P&L ₹123.45')
    expect(overTheCharts(summary)).toBe(true)
  })

  it('hides the end of the day when asked, and shows it again when the day ends after a seek back', async () => {
    const frames = stubFrames()
    const { stream, sent } = await watch()
    const send = sender(stream, frames)
    send(['end', ENDED], ['state', state(22_500, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name: 'Hide the end of the day' }))
    expect(ended()).not.toBeInTheDocument()
    send(['end', ENDED])
    expect(ended()).not.toBeInTheDocument()
    seekTo(at(5))
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(5) }]))
    send(['state', state(5, { playing: false })])
    send(['end', ENDED])
    expect(ended()).toBeInTheDocument()
  })

  it('puts the notice that an earlier replay was closed over the charts, never above the strip', async () => {
    const notice = await watchedTwice()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(overTheCharts(notice)).toBe(true)
  })

  it('hides the notice when asked, and keeps it out of the picker opened afterwards', async () => {
    await watchedTwice()
    await userEvent.click(await screen.findByRole('button', { name: 'Hide the notice' }))
    expect(screen.queryByText(CLOSED_FIRST)).not.toBeInTheDocument()
    await changeTheDay()
    expect(screen.getByRole('form', { name: 'Open a day' })).toBeVisible()
    expect(screen.queryByText(CLOSED_FIRST)).not.toBeInTheDocument()
  })

  it("holds both words of the strip's two-way buttons, the other one hidden, so a press never changes their width", async () => {
    await watch()
    const change = within(strip()).getByRole('button', { name: 'Change the day' })
    expect(within(change).getByText('Keep this day')).toHaveAttribute('aria-hidden', 'true')
    await userEvent.click(change)
    const keep = within(strip()).getByRole('button', { name: 'Keep this day' })
    expect(within(keep).getByText('Change the day')).toHaveAttribute('aria-hidden', 'true')
    const panel = within(strip()).getByRole('button', { name: 'Show panel' })
    expect(within(panel).getByText('Hide panel')).toHaveAttribute('aria-hidden', 'true')
  })
})

describe('a notice over the charts', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('goes by itself once it has been shown long enough to read', async () => {
    Object.defineProperty(document, 'fullscreenEnabled', { configurable: true, value: true })
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
      configurable: true,
      value: vi.fn().mockRejectedValue(new TypeError('not granted')),
    })
    await watch()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      await act(async () => {
        fireEvent.click(screen.getByRole('button', { name: 'Full screen' }))
      })
      act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
      expect(screen.getByText(REFUSED)).toBeInTheDocument()
      act(() => vi.advanceTimersByTime(1))
      expect(screen.queryByText(REFUSED)).not.toBeInTheDocument()
    } finally {
      vi.useRealTimers()
      Reflect.deleteProperty(document, 'fullscreenEnabled')
      Reflect.deleteProperty(HTMLElement.prototype, 'requestFullscreen')
    }
  })

  it('calls its end once, after its time, and never for a notice gone before it', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      const faded = vi.fn()
      const { rerender } = renderHook(({ said }) => useFading(said, faded), { initialProps: { said: SAID as string | null } })
      act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
      rerender({ said: null })
      act(() => vi.advanceTimersByTime(NOTICE_MS))
      expect(faded).not.toHaveBeenCalled()
      rerender({ said: SAID })
      act(() => vi.advanceTimersByTime(NOTICE_MS))
      expect(faded).toHaveBeenCalledOnce()
    } finally {
      vi.useRealTimers()
    }
  })

  it('starts its time again when it is said again, and calls the newest end it was given', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      const first = vi.fn()
      const newest = vi.fn()
      const { rerender } = renderHook(({ said, faded }) => useFading(said, faded), { initialProps: { said: 1, faded: first } })
      act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
      rerender({ said: 2, faded: first })
      act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
      rerender({ said: 2, faded: newest })
      expect(first).not.toHaveBeenCalled()
      act(() => vi.advanceTimersByTime(1))
      expect(newest).toHaveBeenCalledOnce()
      expect(first).not.toHaveBeenCalled()
    } finally {
      vi.useRealTimers()
    }
  })
})
