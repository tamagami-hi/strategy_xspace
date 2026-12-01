import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { ReplayMargin } from '../../src/api/types/replay'
import { type Route, type Sent, json } from '../pages/admin/serve'
import { at, fill, state, stubFrames } from './fixtures'
import { sender, watch, watchWithTheStraddle } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const KNOWN: ReplayMargin = {
  ts: at(60),
  margin_paise: 7_280_000,
  span_paise: 780_000,
  elm_paise: 6_500_000,
  premium_paise: 0,
  next_ts: null,
  files: ['nsccl.20261029.i1', 'F_AEL_OPT_CONTRACTS_29102026.csv.gz'],
  prior_eod: false,
  partial: false,
  excludes: null,
  unknown: [],
}
const NO_FILE: ReplayMargin = {
  ...KNOWN,
  margin_paise: null,
  span_paise: null,
  elm_paise: null,
  files: [],
  unknown: [{ code: 'no_file', words: 'no SPAN file was in force for NIFTY' }],
}
const PARTS = 'SPAN ₹7,800.00 · exposure ₹65,000.00 · premium ₹0.00'
const LATER: ReplayMargin = { ...KNOWN, margin_paise: 9_100_000 }
const PENDING: Route = () => new Response(new ReadableStream({ start() {} }), { headers: { 'content-type': 'application/json' } })

function marginPath(ts: number) {
  return `/api/v1/replays/r1/margin?ts=${ts}`
}

function answering(...answers: [number, ReplayMargin][]): Record<string, Route> {
  return Object.fromEntries(answers.map(([ts, answer]) => [`GET ${marginPath(ts)}`, json({ ...answer, ts })] as const))
}

function marginReads(sent: Sent[]) {
  return sent.filter((each) => each.path.includes('/margin')).map((each) => each.path)
}

function marginLine() {
  const panel = screen.getByRole('region', { name: 'Positions and P&L' })
  return within(panel).getByRole('group', { name: 'Margin in use' })
}

async function filledAt(seconds: number, routes: Record<string, Route>) {
  const frames = stubFrames()
  const watched = await watchWithTheStraddle(routes)
  const send = sender(watched.stream, frames)
  send(['fill', fill(seconds)], ['state', state(seconds)])
  return { ...watched, send }
}

describe('the margin in use in a replay', () => {
  it('reads nothing before the strategy has traded, and says nothing is held', async () => {
    const { sent } = await watchWithTheStraddle()
    expect(marginLine()).toHaveTextContent('Margin in use')
    expect(marginLine()).toHaveTextContent('nothing is held yet')
    expect(marginLine()).not.toHaveTextContent('₹')
    await act(() => new Promise((done) => setTimeout(done, 50)))
    expect(marginReads(sent)).toEqual([])
  })

  it('reads the margin at the second shown once traded, in rupees with its parts and files', async () => {
    const { sent } = await filledAt(60, answering([at(60), KNOWN]))
    await waitFor(() => expect(marginLine()).toHaveTextContent('₹72,800.00'))
    expect(marginLine()).toHaveTextContent(PARTS)
    expect(marginLine().querySelector('strong')?.getAttribute('title')).toBe(
      'from nsccl.20261029.i1, F_AEL_OPT_CONTRACTS_29102026.csv.gz',
    )
    expect(marginReads(sent)).toEqual([marginPath(at(60))])
  })

  it('names what the figure stands on as a run names it', async () => {
    const marked = { ...KNOWN, prior_eod: true, partial: true, excludes: 'delivery_margin' as const }
    await filledAt(60, answering([at(60), marked]))
    await waitFor(() =>
      expect(marginLine()).toHaveTextContent(
        `${PARTS}; the previous session's end-of-day file stood in until the day's first file; the files were stored only in part; a floor: the delivery margin is not in it`,
      ),
    )
  })

  it('says why it is unknown, never a zero', async () => {
    await filledAt(60, answering([at(60), NO_FILE]))
    await waitFor(() => expect(marginLine()).toHaveTextContent('Margin unknown: no SPAN file was in force for NIFTY'))
    expect(marginLine()).not.toHaveTextContent('₹')
  })

  it('names each cause once when there are several', async () => {
    const elm = { code: 'no_elm', words: 'NIFTY 2026-11-03 25000 CE has no exposure margin rate' }
    const two = { ...NO_FILE, unknown: [...NO_FILE.unknown, elm, elm] }
    await filledAt(60, answering([at(60), two]))
    await waitFor(() =>
      expect(marginLine()).toHaveTextContent(
        'Margin unknown: no SPAN file was in force for NIFTY; NIFTY 2026-11-03 25000 CE has no exposure margin rate',
      ),
    )
  })

  it('says a margin it could not read could not be read', async () => {
    await filledAt(60, {})
    await waitFor(() => expect(marginLine()).toHaveTextContent('The margin could not be read'))
  })

  it('reads it again only on a fill, when the replay reaches the second it may move, and on a seek back', async () => {
    const routes = answering([at(60), { ...KNOWN, next_ts: at(300) }], [at(300), KNOWN], [at(250), NO_FILE])
    const { sent, send } = await filledAt(60, routes)
    await waitFor(() => expect(marginReads(sent)).toEqual([marginPath(at(60))]))
    send(['state', state(120)], ['state', state(299)])
    await act(() => new Promise((done) => setTimeout(done, 50)))
    expect(marginReads(sent)).toEqual([marginPath(at(60))])
    send(['state', state(300)])
    await waitFor(() => expect(marginReads(sent).at(-1)).toBe(marginPath(at(300))))
    send(['state', state(250)])
    await waitFor(() => expect(marginLine()).toHaveTextContent('Margin unknown'))
    send(['state', state(30)])
    await waitFor(() => expect(marginLine()).toHaveTextContent('nothing is held yet'))
    expect(marginReads(sent)).toEqual([marginPath(at(60)), marginPath(at(300)), marginPath(at(250))])
  })

  it("never shows a later second's figure after a seek back, while the earlier second is read", async () => {
    const routes = { ...answering([at(60), { ...KNOWN, next_ts: at(300) }], [at(300), LATER]), [`GET ${marginPath(at(250))}`]: PENDING }
    const { send } = await filledAt(60, routes)
    await waitFor(() => expect(marginLine()).toHaveTextContent('₹72,800.00'))
    send(['state', state(300)])
    await waitFor(() => expect(marginLine()).toHaveTextContent('₹91,000.00'))
    send(['state', state(250)])
    await act(() => new Promise((done) => setTimeout(done, 50)))
    expect(marginLine()).not.toHaveTextContent('₹91,000.00')
    expect(marginLine()).toHaveTextContent('reading the SPAN files')
  })

  it('reads a margin it could not read again once the replay has moved a minute on', async () => {
    const { sent, send } = await filledAt(60, answering([at(120), KNOWN]))
    await waitFor(() => expect(marginLine()).toHaveTextContent('The margin could not be read'))
    send(['state', state(119)])
    await act(() => new Promise((done) => setTimeout(done, 50)))
    expect(marginReads(sent).at(-1)).toBe(marginPath(at(60)))
    send(['state', state(120)])
    await waitFor(() => expect(marginLine()).toHaveTextContent('₹72,800.00'))
    expect(marginReads(sent).at(-1)).toBe(marginPath(at(120)))
  })

  it('calls the figure a floor only when the answer names what it leaves out', async () => {
    const { excludes: _left, ...unnamed } = KNOWN
    await filledAt(60, answering([at(60), unnamed as ReplayMargin]))
    await waitFor(() => expect(marginLine()).toHaveTextContent('₹72,800.00'))
    expect(marginLine()).not.toHaveTextContent('a floor')
  })

  it('reads nothing for a day watched with no strategy, its panel shown', async () => {
    const { sent } = await watch()
    await userEvent.click(screen.getByRole('button', { name: 'Show panel' }))
    expect(screen.getByRole('region', { name: 'Positions and P&L' })).toHaveTextContent('No strategy is attached')
    await act(() => new Promise((done) => setTimeout(done, 50)))
    expect(marginReads(sent)).toEqual([])
  })
})
