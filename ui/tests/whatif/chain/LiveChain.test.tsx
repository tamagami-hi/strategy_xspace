import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { LiveChain, LiveQuote } from '../../../src/api/types/live'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { pointer } from '../../../src/whatif/pointer'
import { held, json } from '../../pages/admin/serve'
import { CHAIN as ON_A_LINE, PICTURE } from '../answers'
import { MINUTE, OPENS, partProps, THREE } from '../timeAnswers'
import { chainAt, chainPath, openChain } from './chainPage'

const NOW = 1_798_432_030_000
const CHAIN = 'GET /api/v1/live/chain?underlying=NIFTY'
const NORMAL = { [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE) }
const RUNNING = { ...partProps().session, live: { snapshot: false, what_if: null } }
const NAME = 'Option chain of the market now'

function quote(price: number | null, changed: Partial<LiveQuote> = {}): LiveQuote {
  return { price_paise: price, heard_ts: NOW - 1_000, missing: price === null ? 'not_traded_today' : null, ...changed }
}

function strikes(count: number, atm: number): LiveChain['strikes'] {
  return Array.from({ length: count }, (_, at) => ({ strike_paise: atm + (at - (count - 1) / 2) * 5_000, ce: quote(10_000 - 50 * at), pe: quote(9_000 + 50 * at) }))
}

function chain(changed: Partial<LiveChain> = {}): LiveChain {
  return {
    underlying: 'NIFTY',
    now_ts: NOW,
    ts: NOW,
    from: 'line',
    expiry: '2026-12-29',
    index_paise: 2_601_235,
    vix_x100: 1_250,
    at_the_money_paise: 2_600_000,
    strikes: strikes(3, 2_600_000),
    ...changed,
  }
}

function openLive(told: () => LiveChain, props: Partial<WhatIfPartProps> = {}, isSeen = true, more: Parameters<typeof openChain>[0] = {}) {
  return openChain({ ...NORMAL, [CHAIN]: () => json(told())(undefined), ...more }, { session: RUNNING, ...props }, isSeen)
}

function after(ms: number) {
  return act(() => vi.advanceTimersByTimeAsync(ms))
}

function cells(strike: string) {
  const row = screen.getByRole('row', { name: new RegExp(strike) })
  return within(row)
    .getAllByRole('cell')
    .map((each) => each.textContent)
}

describe('the chain of the market now', () => {
  beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true }))
  afterEach(() => void vi.useRealTimers())

  it("opens on the market's own prices while the day runs, before there is a picture too", async () => {
    const { sent } = openLive(chain, { picture: null })
    expect(await screen.findByRole('table', { name: NAME })).toBeVisible()
    expect(screen.getByRole('radio', { name: 'Real' })).toBeChecked()
    expect(screen.queryByRole('radio', { name: 'Live' })).toBeNull()
    expect(sent.map(({ path }) => path)).toEqual(['/api/v1/live/chain?underlying=NIFTY'])
    expect(cells('26,000')).toEqual(['99.50', '90.50'])
    expect(screen.getByText('At 09:57:10 the index stands at 26,012.35 and India VIX at 12.50.')).toBeVisible()
    expect(screen.getByText('Followed: 3 strikes from 25,950 to 26,050, of the nearest expiry, 29 December 2026.')).toBeVisible()
    expect(screen.queryByText(/stopped at/)).toBeNull()
    expect(screen.queryByText(/The spread/)).toBeNull()
  })

  it('moves every second, and shows which way a price went', async () => {
    let step = 0
    const told = () => chain({ ts: NOW + step * 1_000, now_ts: NOW + step * 1_000, strikes: [{ strike_paise: 2_600_000, ce: quote(9_950 + 5 * step), pe: quote(9_050 - 5 * step) }] })
    const { sent } = openLive(told)
    const call = () => screen.getByRole('button', { name: /26,000 CE/ })
    await screen.findByRole('table', { name: NAME })
    expect(call()).not.toHaveAttribute('data-moved')
    for (const each of [1, 2, 3]) {
      step = each
      await after(1_000)
      await waitFor(() => expect(cells('26,000')).toEqual([(99.5 + 0.05 * each).toFixed(2), (90.5 - 0.05 * each).toFixed(2)]))
      expect(call()).toHaveAttribute('data-moved', 'up')
      expect(screen.getByRole('button', { name: /26,000 PE/ })).toHaveAttribute('data-moved', 'down')
    }
    expect(sent).toHaveLength(4)
  })

  it('says that the prices stopped, and asks less often once a minute has gone by', async () => {
    let now = NOW + 35_000
    const { sent } = openLive(() => chain({ now_ts: now }))
    expect(await screen.findByText('The prices stopped at 09:57:10, 35 seconds ago. What stands below is of then.')).toBeVisible()
    now = NOW + 180_000
    await after(1_000)
    expect(await screen.findByText(/stopped at 09:57:10, 3 minutes ago/)).toBeVisible()
    const asked = sent.length
    await after(9_000)
    expect(sent).toHaveLength(asked)
    await after(1_500)
    expect(sent).toHaveLength(asked + 1)
  })

  it('carries no price on: an old one has its time, and one that is not there says why', async () => {
    const rows: LiveChain['strikes'] = [
      { strike_paise: 2_595_000, ce: quote(11_000, { heard_ts: NOW - 6_000 }), pe: quote(null) },
      { strike_paise: 2_600_000, ce: quote(9_950, { heard_ts: NOW - 5_000 }), pe: quote(null, { heard_ts: null, missing: 'no_price_yet' }) },
      { strike_paise: 2_605_000, ce: null, pe: quote(9_100) },
    ]
    openLive(() => chain({ index_paise: null, vix_x100: null, strikes: rows }))
    await screen.findByRole('table', { name: NAME })
    expect(cells('25,950')).toEqual(['110.0009:57:04', 'not traded today'])
    expect(cells('26,000')).toEqual(['99.50', 'no price yet'])
    expect(cells('26,050')).toEqual(['not listed', '91.00'])
    expect(screen.getByText('At 09:57:10 the index is unknown.')).toBeVisible()
    expect(screen.getByText('A time below a price: nothing was heard of that option since.')).toBeVisible()
  })

  it("says so when the prices come from the recorder's file, and when there is none yet", async () => {
    let told = chain({ from: 'file', strikes: [{ strike_paise: 2_600_000, ce: quote(9_950, { heard_ts: null }), pe: quote(9_050, { heard_ts: null }) }] })
    openLive(() => told)
    expect(await screen.findByText(/come from the recorder's file, which does not say how old/)).toBeVisible()
    expect(cells('26,000')).toEqual(['99.50', '90.50'])
    told = chain({ ts: null, from: null, expiry: null, strikes: [] })
    await after(1_000)
    expect(await screen.findByText('No live price of an option has come yet.')).toBeVisible()
  })

  it('shows ten strikes on either side of the money first, and all that are followed on a press', async () => {
    openLive(() => chain({ strikes: strikes(101, 2_600_000) }))
    const table = await screen.findByRole('table', { name: NAME })
    expect(within(table).getAllByRole('row')).toHaveLength(22)
    await userEvent.click(screen.getByRole('button', { name: 'Show all 101 strikes' }))
    expect(within(table).getAllByRole('row')).toHaveLength(102)
    await userEvent.click(screen.getByRole('button', { name: 'Show the 21 around the money' }))
  })

  it('adds the chart of a price that is pressed', async () => {
    const onChart = vi.fn()
    openLive(chain, { onChart, shown: ['pe:2600000'] })
    await userEvent.click(await screen.findByRole('button', { name: 'Chart of 26,000 CE, ₹99.50' }))
    expect(onChart.mock.calls).toEqual([['ce:2600000']])
    expect(screen.getByRole('button', { name: '26,000 PE, ₹90.50, has a chart' })).toBeVisible()
  })

  it('gives way to a line that is chosen, and asks for nothing while nobody sees it', async () => {
    const { sent, seen } = openLive(chain, {}, false)
    await after(3_000)
    expect(sent).toEqual([])
    seen.show(() => true)
    await screen.findByRole('table', { name: NAME })
    await userEvent.click(screen.getByRole('radio', { name: 'Normal' }))
    expect(await screen.findByRole('table', { name: 'Option chain on the normal line' })).toBeVisible()
    const asked = sent.length
    await after(3_000)
    expect(sent).toHaveLength(asked)
    await userEvent.click(screen.getByRole('radio', { name: 'Real' }))
    expect(await screen.findByRole('table', { name: NAME })).toBeVisible()
  })

  it('shows an earlier minute while the pointer is on it, and the market again when it leaves', async () => {
    const now = THREE + 2 * MINUTE
    const [earlier, first] = [chainPath('real', THREE - 60 * MINUTE, 3), chainPath('real', OPENS + 5 * MINUTE, 3)]
    const there = held()
    const { sent } = openLive(chain, { picture: { ...PICTURE, version: 3, minute_ts: now } }, true, {
      [`GET ${earlier}`]: there.route,
      [`GET ${first}`]: chainAt('real', OPENS + 5 * MINUTE, { version: 3 }),
    })
    await screen.findByRole('table', { name: NAME })
    act(() => pointer.put(THREE - 60 * MINUTE))
    await waitFor(() => expect(sent.at(-1)?.path).toBe(earlier))
    expect(screen.getByRole('table', { name: NAME })).toBeVisible()
    act(() => there.answer({ ...ON_A_LINE, line: 'real', ts: THREE - 60 * MINUTE, version: 3 }))
    expect(await screen.findByRole('table', { name: 'Option chain on the real day' })).toBeVisible()
    expect(screen.getByRole('radio', { name: 'Real' })).toBeChecked()
    expect(screen.getByText(/^At 14:00 the index stands at/)).toBeVisible()
    expect(screen.getByText('In small type below each price: the price at 15:02.')).toBeVisible()
    act(() => pointer.put(null))
    expect(await screen.findByRole('table', { name: NAME })).toBeVisible()
    for (const minute of [now, now + 5 * MINUTE, OPENS + 4 * MINUTE]) {
      act(() => pointer.put(minute))
      await after(700)
      expect(screen.getByRole('table', { name: NAME })).toBeVisible()
    }
    act(() => pointer.put(OPENS + 5 * MINUTE))
    expect(await screen.findByRole('table', { name: 'Option chain on the real day' })).toBeVisible()
    expect(sent.map(({ path }) => path).filter((path) => path.includes('what-if'))).toEqual([earlier, first])
  })

  it.each([
    ['a past day', undefined],
    ['a snapshot', { snapshot: true, what_if: null }],
  ])('is not asked for on %s, on the real day neither', async (_, live) => {
    const real = chainPath('real', THREE)
    const { sent } = openLive(chain, { session: { ...RUNNING, live } }, true, { [`GET ${real}`]: chainAt('real', THREE) })
    expect(await screen.findByRole('table', { name: 'Option chain on the normal line' })).toBeVisible()
    expect(screen.getByRole('radio', { name: 'Normal' })).toBeChecked()
    await userEvent.click(screen.getByRole('radio', { name: 'Real' }))
    expect(await screen.findByRole('table', { name: 'Option chain on the real day' })).toBeVisible()
    expect(sent.map(({ path }) => path)).toEqual([chainPath('normal', THREE), real])
  })
})
