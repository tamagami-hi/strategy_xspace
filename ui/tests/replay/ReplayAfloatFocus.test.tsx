import { act, fireEvent, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { NOTICE_MS } from '../../src/replay/Afloat'
import { state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { sender, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const ENDED = { summary: { net_pnl: { value: 12_345, n: 1, unit: 'paise' } } }
const REFUSED = 'The browser did not allow full screen'
const LAST_SECOND = 22_500

function play() {
  return screen.getByRole('button', { name: 'Play' })
}

function refusing() {
  Object.defineProperty(document, 'fullscreenEnabled', { configurable: true, value: true })
  Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', {
    configurable: true,
    value: vi.fn().mockRejectedValue(new TypeError('not granted')),
  })
}

async function refused() {
  await act(async () => {
    fireEvent.click(screen.getByRole('button', { name: 'Full screen' }))
  })
}

describe('the focus and the time of what floats over the charts', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })
  afterEach(() => {
    vi.useRealTimers()
    Reflect.deleteProperty(document, 'fullscreenEnabled')
    Reflect.deleteProperty(HTMLElement.prototype, 'requestFullscreen')
  })

  it('gives the focus to Play when the end of the day is hidden', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['end', ENDED], ['state', state(LAST_SECOND, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name: 'Hide the end of the day' }))
    expect(screen.queryByRole('status', { name: 'End of the day' })).not.toBeInTheDocument()
    expect(play()).toHaveFocus()
  })

  it('gives the focus to Play when a notice goes by itself while its Hide has the focus', async () => {
    refusing()
    await watch()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await refused()
    act(() => screen.getByRole('button', { name: 'Hide the refusal' }).focus())
    act(() => vi.advanceTimersByTime(NOTICE_MS))
    expect(screen.queryByText(REFUSED)).not.toBeInTheDocument()
    expect(play()).toHaveFocus()
  })

  it('leaves the focus where it is when a notice that holds none goes by itself', async () => {
    refusing()
    await watch()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await refused()
    const slider = screen.getByRole('slider', { name: 'Seek' })
    act(() => slider.focus())
    act(() => vi.advanceTimersByTime(NOTICE_MS))
    expect(screen.queryByText(REFUSED)).not.toBeInTheDocument()
    expect(slider).toHaveFocus()
  })

  it('starts the refusal over when full screen is refused again', async () => {
    refusing()
    await watch()
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await refused()
    act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
    await refused()
    act(() => vi.advanceTimersByTime(NOTICE_MS - 1))
    expect(screen.getByText(REFUSED)).toBeInTheDocument()
    act(() => vi.advanceTimersByTime(1))
    expect(screen.queryByText(REFUSED)).not.toBeInTheDocument()
  })
})
