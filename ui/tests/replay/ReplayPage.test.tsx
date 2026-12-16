import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { at, event, fill, position, state, stubFrames, trade } from './fixtures'
import { LOST_GRACE_MS } from '../../src/replay/stream'
import { resetCharts } from './lightweightCharts'
import { PATH, controls, futuresPath, replayRoutes, sender, watch, watchWithTheStraddle } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

function clockChanges(clock: HTMLElement) {
  const observer = new MutationObserver(() => undefined)
  observer.observe(clock, { characterData: true, childList: true, subtree: true })
  return () => observer.takeRecords().length
}

describe('ReplayPage', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('shows the state of the session before anything plays', async () => {
    await watch()
    expect(await screen.findByText(/Spot ₹25,000.00/)).toBeInTheDocument()
    expect(screen.getByText(/VIX 14.25/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Play' })).toBeInTheDocument()
    expect(screen.queryByText('Paused')).not.toBeInTheDocument()
  })

  it('leaves an unknown spot blank, never a zero', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['state', state(4, { spot_paise: null, vix_x100: null })])
    expect(screen.queryByText(/Spot ₹/)).not.toBeInTheDocument()
    expect(screen.getByText('Spot unknown')).toBeInTheDocument()
  })

  it("at 60x-sized bursts of state events updates the clock's DOM at most once a frame", async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    const clock = screen.getByRole('timer', { name: 'Replay clock' })
    const counted = clockChanges(clock)
    act(() => {
      Array.from({ length: 60 }, (_, each) => each + 1).forEach((seconds) => stream.send('state', state(seconds)))
    })
    expect(clock).toHaveTextContent('09:15:00')
    expect(counted()).toBe(0)
    act(() => frames.run())
    expect(clock).toHaveTextContent('09:16:00')
    expect(counted()).toBe(1)
    act(() => frames.run())
    expect(counted()).toBe(0)
  })

  it('changes what it shows at most three times a second, however often the frames come', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    const clock = screen.getByRole('timer', { name: 'Replay clock' })
    sender(stream, frames)(['state', state(1)])
    expect(clock).toHaveTextContent('09:15:01')
    act(() => {
      stream.send('state', state(2))
      frames.run(16)
      frames.run(300)
    })
    expect(clock).toHaveTextContent('09:15:01')
    act(() => frames.run(20))
    expect(clock).toHaveTextContent('09:15:02')
  })

  it("lists fills, the strategy's events and gaps, each with its second, and the instruments by name", async () => {
    const frames = stubFrames()
    const { stream } = await watchWithTheStraddle()
    sender(stream, frames)(
      ['event', event(5, { detail: '{"on":"entry"}' })],
      ['fill', fill(6)],
      ['gap', { from_ts: at(7), to_ts: at(9) }],
      ['state', state(10)],
    )
    const list = within(screen.getByRole('list', { name: 'Events' }))
    expect(await list.findByRole('button', { name: '09:15:06, Sold 65 NIFTY 25,000 CE at ₹101.70, Leg 1, entry: go there' })).toHaveTextContent('Leg 1, entry')
    expect(list.getByRole('button', { name: /^09:15:05, Re-entry armed, / })).toHaveTextContent('on entry')
    expect(list.getByRole('button', { name: '09:15:07, No data captured, until 09:15:09: go there' })).toHaveTextContent('until 09:15:09')
  })

  it('shows a position while it is open, then among the closed with its exit and P&L', async () => {
    const frames = stubFrames()
    const { stream } = await watchWithTheStraddle()
    const send = sender(stream, frames)
    send(['fill', fill(300)], ['state', state(301, { positions: [position()] })])
    const open = await screen.findByRole('list', { name: 'Open positions' })
    expect(await within(open).findByText('65 NIFTY 25,000 CE')).toBeInTheDocument()
    expect(open).toHaveTextContent('₹760.50')
    expect(screen.queryByRole('list', { name: 'Closed positions' })).not.toBeInTheDocument()
    send(['fill', fill(900, { side: 'buy', reason: 'stop_loss', price_paise: 12_000 })], ['state', state(901, { closed: [trade()] })])
    expect(screen.queryByRole('list', { name: 'Open positions' })).not.toBeInTheDocument()
    expect(screen.getByRole('list', { name: 'Closed positions' })).toHaveTextContent('out at ₹120.00 at 09:30:00, stop loss')
    expect(screen.getByRole('list', { name: 'Events' })).toHaveTextContent('-₹1,189.50')
  })

  it('names each instrument from its key, with no request to name it', async () => {
    const frames = stubFrames()
    const { stream, sent } = await watchWithTheStraddle()
    const send = sender(stream, frames)
    send(['fill', fill(300)], ['state', state(301, { positions: [position()] })])
    await screen.findAllByText(/NIFTY 25,000 CE/)
    send(['fill', fill(900, { side: 'buy', reason: 'target' })], ['state', state(901, { closed: [trade()] })])
    expect(screen.getByRole('list', { name: 'Closed positions' })).toHaveTextContent('NIFTY 25,000 CE')
    expect(sent.filter((each) => each.path.startsWith('/api/v1/market/instruments')).map((each) => each.path)).toEqual([futuresPath('NIFTY')])
  })

  it('shows the net, the charges and the slippage of the state', async () => {
    const frames = stubFrames()
    const { stream } = await watchWithTheStraddle()
    const pnl = { realised_paise: 100_000, unrealised_paise: 50_000, charges_paise: 6_203, slippage_paise: 1_500, slippage_pct_paise: null }
    sender(stream, frames)(['fill', fill(300)], ['state', state(301, { pnl })])
    expect(screen.getByRole('group', { name: 'Net so far' })).toHaveTextContent('₹1,437.97')
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('1 fill · excl. brokerage')
    expect(screen.getByRole('group', { name: 'Measured slippage' })).toHaveTextContent('₹15.00')
    expect(screen.getByRole('group', { name: 'Percentage slippage' })).toHaveTextContent('unset')
  })

  it('hides the panel of a day watched with no strategy until it is asked for, and then says why it is empty', async () => {
    await watch()
    expect(screen.queryByRole('complementary', { name: 'The strategy' })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show panel' }))
    const panel = screen.getByRole('complementary', { name: 'The strategy' })
    expect(panel).toHaveTextContent('No strategy is attached, so there are no positions or P&L.')
    expect(within(panel).queryByRole('group', { name: 'Net so far' })).not.toBeInTheDocument()
    expect(within(panel).getByRole('region', { name: "The strategy's events" })).toHaveTextContent('Nothing has happened yet')
  })

  it('shows the panel of a day watched with a strategy, until it is hidden', async () => {
    await watchWithTheStraddle()
    expect(screen.getByRole('region', { name: 'Positions and P&L' })).toHaveTextContent('No position yet')
    await userEvent.click(screen.getByRole('button', { name: 'Hide panel' }))
    expect(screen.queryByRole('complementary', { name: 'The strategy' })).not.toBeInTheDocument()
  })

  it('fills the screen and leaves it, where the browser can', async () => {
    const asked = vi.fn(() => Promise.resolve())
    const left = vi.fn(() => Promise.resolve())
    const full: { on: Element | null } = { on: null }
    Object.defineProperties(document, {
      fullscreenEnabled: { configurable: true, value: true },
      fullscreenElement: { configurable: true, get: () => full.on },
      exitFullscreen: { configurable: true, value: left },
    })
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', { configurable: true, value: asked })
    await watch()
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    expect(asked).toHaveBeenCalledOnce()
    expect(asked.mock.contexts[0]).toContainElement(screen.getByRole('timer', { name: 'Replay clock' }))
    full.on = document.body
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    expect(left).toHaveBeenCalledOnce()
    for (const name of ['fullscreenEnabled', 'fullscreenElement', 'exitFullscreen']) {
      Reflect.deleteProperty(document, name)
    }
    Reflect.deleteProperty(HTMLElement.prototype, 'requestFullscreen')
  })

  it('says so when the browser refuses full screen, until it allows it', async () => {
    Object.defineProperty(document, 'fullscreenEnabled', { configurable: true, value: true })
    const asked = vi.fn().mockRejectedValueOnce(new TypeError('not granted')).mockResolvedValueOnce(undefined)
    Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', { configurable: true, value: asked })
    await watch()
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    const refused = await screen.findByText('The browser did not allow full screen')
    expect(within(screen.getByRole('group', { name: 'The day watched' })).queryByText(/did not allow/)).not.toBeInTheDocument()
    expect(refused.compareDocumentPosition(screen.getByRole('region', { name: 'Controls' })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    await waitFor(() => expect(screen.queryByText('The browser did not allow full screen')).not.toBeInTheDocument())
    Reflect.deleteProperty(document, 'fullscreenEnabled')
    Reflect.deleteProperty(HTMLElement.prototype, 'requestFullscreen')
  })

  it('offers no full screen where the browser cannot', async () => {
    await watch()
    expect(screen.queryByRole('button', { name: 'Full screen' })).not.toBeInTheDocument()
  })

  it('says the day has ended, with its metrics', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['end', { summary: { net_pnl: { value: 12_345, n: 1, unit: 'paise' } } }])
    const summary = screen.getByRole('status', { name: 'End of the day' })
    expect(summary).toHaveTextContent('The day has ended')
    expect(summary).toHaveTextContent('Net P&L ₹123.45')
  })

  it('says nothing of an end that gives no summary, with no strategy attached', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['end', { summary: null }])
    expect(screen.queryByRole('status', { name: 'End of the day' })).not.toBeInTheDocument()
  })

  it('says the stream dropped once it stays down past the grace, until a state comes back', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    const send = sender(stream, frames)
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      act(() => stream.fail())
      send()
      act(() => vi.advanceTimersByTime(LOST_GRACE_MS - 1))
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
      act(() => vi.advanceTimersByTime(1))
      expect(screen.getByRole('alert')).toHaveTextContent('The stream dropped')
      send(['state', state(3)])
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('never says the stream dropped when a state comes back within the grace', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    const send = sender(stream, frames)
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      act(() => stream.fail())
      send()
      act(() => vi.advanceTimersByTime(LOST_GRACE_MS - 1))
      send(['state', state(3)])
      act(() => vi.advanceTimersByTime(LOST_GRACE_MS))
      expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    } finally {
      vi.useRealTimers()
    }
  })

  it('sends the controls it is asked for', async () => {
    const frames = stubFrames()
    const { sent, stream } = await watch()
    sender(stream, frames)(['state', state(3, { playing: false, speed: 1 })])
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    await userEvent.click(screen.getByRole('button', { name: 'Step one second' }))
    await userEvent.click(within(screen.getByRole('group', { name: 'Speed' })).getByRole('button', { name: '30x' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(4))
    expect(controls(sent)).toEqual([{ action: 'play' }, { action: 'step', seconds: 1 }, { action: 'speed', speed: 30 }])
  })

  it('says a control that fails', async () => {
    const frames = stubFrames()
    const { stream } = await watch(
      PATH,
      replayRoutes({
        'POST /api/v1/replays/r1/control': json({ error: { code: 'not_found', message: 'the replay has closed' } }, 404),
      }),
    )
    sender(stream, frames)(['state', state(3, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the replay has closed')
  })
})
