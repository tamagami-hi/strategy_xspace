import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { Chain, ChainSide } from '../../src/api/types/market'
import { CATALOGUE } from '../builder/catalogue'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'

const DAYS = '/api/v1/market/days?source=index:NIFTY'
const AT_0920 = '/api/v1/market/chain?underlying=NIFTY&date=2026-10-30&time=09:20:00'
const PICKED_ON = '2026-10-30T09:20:00'

function side(ltp: number | null, delta: number | null): ChainSide {
  return { key: null, ltp_paise: ltp, bid_paise: 10000, ask_paise: 10101, oi: 1500, volume: 20, iv: 0.12, delta }
}

const CHAIN: Chain = {
  ts: Date.UTC(2026, 9, 30, 3, 50),
  spot_paise: 2_500_400,
  vix_x100: 1400,
  expiry: '2026-11-03',
  forward_paise: 2_501_000,
  risk_free_rate_ppb: 55_000_000,
  strikes: [
    { strike_paise: 2_490_000, ce: side(15000, 0.61), pe: side(5000, -0.39) },
    { strike_paise: 2_500_000, ce: side(10250, 0.52), pe: side(9875, -0.48) },
    { strike_paise: 2_510_000, ce: side(7000, 0.4), pe: side(14000, -0.6) },
    { strike_paise: 2_520_000, ce: side(4000, 0.2534), pe: side(20000, -0.75) },
  ],
}

const DAY = { in_store: true, seconds: 23140, expiry: '2026-11-03', schema_version: 2, axis_trusted: true }

const ROUTES = {
  'GET /api/v1/market/underlyings': json(CATALOGUE),
  [`GET ${DAYS}`]: json({
    days: [
      { ...DAY, date: '2026-07-01', schema_version: 1, axis_trusted: false },
      { ...DAY, date: '2026-10-29' },
      { ...DAY, date: '2026-10-30' },
    ],
  }),
  [`GET ${AT_0920}`]: json(CHAIN),
}

function legs() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}').legs
}

async function open(routes = {}) {
  const rendered = renderAt('/strategies/new', { ...ROUTES, ...routes })
  const [nifty] = await screen.findAllByRole('radio', { name: 'NIFTY' })
  await userEvent.click(nifty)
  await userEvent.click(await screen.findByRole('button', { name: 'Show the option chain' }))
  return rendered
}

async function pick(cell: string) {
  await userEvent.click(await screen.findByRole('button', { name: cell }))
  return within(screen.getByRole('group', { name: 'Keep the pick as' }))
}

describe('the option chain panel', () => {
  it('asks for nothing until it is shown', async () => {
    const { sent } = renderAt('/strategies/new', ROUTES)
    await screen.findAllByRole('radio', { name: 'NIFTY' })
    expect(sent.filter((each) => each.path.includes('/market/chain') || each.path.includes('/market/days'))).toEqual([])
  })

  it("shows the newest trusted day at the strategy's entry second, and the untrusted day disabled", async () => {
    await open()
    expect(await screen.findByRole('table', { name: 'Option chain' })).toBeInTheDocument()
    const day = screen.getByLabelText('Day') as HTMLSelectElement
    expect(day.value).toBe('2026-10-30')
    const options = within(day).getAllByRole('option') as HTMLOptionElement[]
    expect(options.map((each) => [each.value, each.disabled])).toEqual([
      ['2026-10-30', false],
      ['2026-10-29', false],
      ['2026-07-01', true],
    ])
    expect(options[0]).toHaveTextContent('2026-10-30, 23,140 seconds, expiry 2026-11-03')
    expect(options[2]).toHaveTextContent('2026-07-01, untrusted strike axis')
    expect(screen.getByLabelText('Second')).toHaveValue('09:20:00')
  })

  it('marks the day whose own chain expires that day, and no other', async () => {
    const days = [
      { ...DAY, date: '2026-10-30' },
      { ...DAY, date: '2026-10-29', expiry: null },
      { ...DAY, date: '2026-10-28', expiry: '2026-10-28' },
    ]
    await open({ [`GET ${DAYS}`]: json({ days }) })
    await screen.findByRole('table', { name: 'Option chain' })
    const options = within(screen.getByLabelText('Day')).getAllByRole('option')
    expect(options.map((each) => [each.textContent, each.getAttribute('title')])).toEqual([
      ['2026-10-30, 23,140 seconds, expiry 2026-11-03', null],
      ['2026-10-29, 23,140 seconds, expiry unknown', null],
      ['2026-10-28 ◆ expiry day, 23,140 seconds, expiry 2026-10-28', 'Expiry day'],
    ])
  })

  it('reads another day and second, and the chain says which second it is', async () => {
    const later = { ...CHAIN, ts: Date.UTC(2026, 9, 29, 4, 0, 3) }
    await open({ 'GET /api/v1/market/chain?underlying=NIFTY&date=2026-10-29&time=09:20:00': json(later) })
    await screen.findByRole('table', { name: 'Option chain' })
    await userEvent.selectOptions(screen.getByLabelText('Day'), '2026-10-29')
    await waitFor(() => expect(screen.getByLabelText('Second')).toHaveValue('09:30:03'))
    expect(screen.getByText('09:20:00 was not captured: this is the latest second before it.')).toBeInTheDocument()
  })

  it('asks for the second typed', async () => {
    const { sent } = await open({
      'GET /api/v1/market/chain?underlying=NIFTY&date=2026-10-30&time=10:00:00': json({ ...CHAIN, ts: Date.UTC(2026, 9, 30, 4, 30) }),
    })
    await screen.findByRole('table', { name: 'Option chain' })
    fireEvent.change(screen.getByLabelText('Second'), { target: { value: '10:00' } })
    await waitFor(() => expect(screen.getByLabelText('Second')).toHaveValue('10:00:00'))
    expect(sent.map((each) => each.path)).toContain('/api/v1/market/chain?underlying=NIFTY&date=2026-10-30&time=10:00:00')
    expect(screen.queryByText(/was not captured/)).not.toBeInTheDocument()
  })

  it('says what the server says when no chain can be read', async () => {
    await open({ [`GET ${AT_0920}`]: json({ error: { code: 'not_found', message: 'no second at or before 09:20:00' } }, 404) })
    expect(await screen.findByRole('alert')).toHaveTextContent('no second at or before 09:20:00')
  })

  it('says when the archive holds no day of the underlying', async () => {
    await open({ [`GET ${DAYS}`]: json({ days: [] }) })
    expect(await screen.findByText('The archive holds no day of NIFTY to pick from.')).toBeInTheDocument()
  })

  it('offers no chain on a stock, which has none', async () => {
    renderAt('/strategies/new', ROUTES)
    await userEvent.click(await screen.findByRole('radio', { name: 'RELIANCE' }))
    expect(screen.queryByRole('button', { name: 'Show the option chain' })).not.toBeInTheDocument()
  })
})

describe('a leg from the chain', () => {
  it('keeps a pick as the exact strike', async () => {
    await open()
    const choices = await pick('CE ₹25,000.00 LTP ₹102.50')
    await userEvent.click(choices.getByRole('button', { name: 'The exact strike ₹25,000.00' }))
    expect(legs()).toHaveLength(3)
    expect(legs()[2]).toMatchObject({
      id: 'leg_3',
      instrument: { type: 'option', side: 'CE' },
      strike: { type: 'chain_pick', mode: 'exact', strike_paise: 2_500_000, picked_on: PICKED_ON },
    })
    expect(screen.queryByRole('group', { name: 'Keep the pick as' })).not.toBeInTheDocument()
  })

  it('keeps a pick as its offset from ATM, counted on listed strikes, above and below', async () => {
    await open()
    await userEvent.click((await pick('CE ₹25,200.00 LTP ₹40.00')).getByRole('button', { name: 'Its offset from ATM: ATM + 2' }))
    expect(legs()[2].strike).toEqual({ type: 'chain_pick', mode: 'offset', steps: 2, picked_on: PICKED_ON })
    await userEvent.click((await pick('PE ₹24,900.00 LTP ₹50.00')).getByRole('button', { name: 'Its offset from ATM: ATM - 1' }))
    expect(legs()[3].strike).toEqual({ type: 'chain_pick', mode: 'offset', steps: -1, picked_on: PICKED_ON })
    expect(legs()[3].instrument).toEqual({ type: 'option', side: 'PE' })
    await userEvent.click((await pick('PE ₹25,000.00 LTP ₹98.75')).getByRole('button', { name: 'Its offset from ATM: ATM' }))
    expect(legs()[4].strike).toEqual({ type: 'chain_pick', mode: 'offset', steps: 0, picked_on: PICKED_ON })
  })

  it('keeps a pick as its premium, at the strategy selection price', async () => {
    await open()
    await userEvent.click((await pick('CE ₹25,000.00 LTP ₹102.50')).getByRole('button', { name: 'Its premium: closest premium ₹102.50' }))
    expect(legs()[2].strike).toEqual({ type: 'closest_premium', target_paise: 10250 })
    await userEvent.selectOptions(screen.getByLabelText('Strikes chosen by'), 'mid')
    await userEvent.click((await pick('CE ₹25,000.00 LTP ₹102.50')).getByRole('button', { name: 'Its premium: closest premium ₹100.51' }))
    expect(legs()[3].strike).toEqual({ type: 'closest_premium', target_paise: 10051 })
  })

  it('keeps a pick as its delta, a put by its absolute value', async () => {
    await open()
    await userEvent.click((await pick('CE ₹25,200.00 LTP ₹40.00')).getByRole('button', { name: 'Its delta: closest delta 0.25' }))
    expect(legs()[2].strike).toEqual({ type: 'closest_delta', target: 0.25 })
    await userEvent.click((await pick('PE ₹25,100.00 LTP ₹140.00')).getByRole('button', { name: 'Its delta: closest delta 0.60' }))
    expect(legs()[3].strike).toEqual({ type: 'closest_delta', target: 0.6 })
  })

  it('offers no delta rule with no rate entered, and says why', async () => {
    const noRate = {
      ...CHAIN,
      risk_free_rate_ppb: null,
      strikes: CHAIN.strikes.map((row) => ({ ...row, ce: row.ce && { ...row.ce, iv: null, delta: null } })),
    }
    await open({ [`GET ${AT_0920}`]: json(noRate) })
    const choices = await pick('CE ₹25,000.00 LTP ₹102.50')
    expect(choices.getByRole('button', { name: 'Its delta' })).toBeDisabled()
    expect(choices.getByText('no rate entered: the delta is unknown')).toBeInTheDocument()
    expect(choices.getByRole('button', { name: 'The exact strike ₹25,000.00' })).toBeEnabled()
  })

  it('says why an unknown delta, price or spot cannot make a rule', async () => {
    const blind = {
      ...CHAIN,
      spot_paise: null,
      strikes: [{ strike_paise: 2_500_000, ce: { ...side(null, null), bid_paise: null }, pe: null }],
    }
    await open({ [`GET ${AT_0920}`]: json(blind) })
    const choices = await pick('CE ₹25,000.00 LTP unknown')
    expect(choices.getByRole('button', { name: 'Its offset from ATM' })).toBeDisabled()
    expect(choices.getByText('the spot is unknown at this second, so no strike is ATM')).toBeInTheDocument()
    expect(choices.getByRole('button', { name: 'Its premium' })).toBeDisabled()
    expect(choices.getByText('no LTP at this second')).toBeInTheDocument()
    expect(choices.getByRole('button', { name: 'Its delta' })).toBeDisabled()
    expect(choices.getByText('the delta is unknown at this second')).toBeInTheDocument()
  })

  it('says no strike is ATM when the spot lies more than half a strike gap beyond the listed strikes', async () => {
    await open({ [`GET ${AT_0920}`]: json({ ...CHAIN, spot_paise: 9_000_000 }) })
    const choices = await pick('CE ₹25,200.00 LTP ₹40.00')
    expect(choices.getByRole('button', { name: 'Its offset from ATM' })).toBeDisabled()
    expect(
      choices.getByText('the spot lies more than half a strike gap beyond the listed strikes, so no strike is ATM'),
    ).toBeInTheDocument()
  })

  it('names the cause the server gives for an unknown delta', async () => {
    const deep = { ...side(10250, null), iv: null, greeks_unknown: 'under_intrinsic' as const }
    await open({ [`GET ${AT_0920}`]: json({ ...CHAIN, strikes: [{ strike_paise: 2_500_000, ce: deep, pe: null }] }) })
    const choices = await pick('CE ₹25,000.00 LTP ₹102.50')
    expect(choices.getByRole('button', { name: 'Its delta' })).toBeDisabled()
    expect(
      choices.getByText('the delta is unknown at this second: the mid of the bid and ask is at or under the intrinsic value'),
    ).toBeInTheDocument()
  })

  it('needs a bid and an ask for a mid premium', async () => {
    const oneSided = { ...CHAIN, strikes: [{ strike_paise: 2_500_000, ce: { ...side(10000, 0.5), bid_paise: 0 }, pe: null }] }
    await open({ [`GET ${AT_0920}`]: json(oneSided) })
    await userEvent.selectOptions(screen.getByLabelText('Strikes chosen by'), 'mid')
    const choices = await pick('CE ₹25,000.00 LTP ₹100.00')
    expect(choices.getByRole('button', { name: 'Its premium' })).toBeDisabled()
    expect(choices.getByText('no bid and ask at this second')).toBeInTheDocument()
  })

  it('adds no leg when the pick is cancelled', async () => {
    await open()
    const choices = await pick('CE ₹25,000.00 LTP ₹102.50')
    await userEvent.click(choices.getByRole('button', { name: 'Cancel' }))
    expect(legs()).toHaveLength(2)
    expect(screen.queryByRole('group', { name: 'Keep the pick as' })).not.toBeInTheDocument()
  })

  it('shows a picked rule on its row and reads the offset and the second it was picked at', async () => {
    await open()
    await userEvent.click((await pick('CE ₹25,200.00 LTP ₹40.00')).getByRole('button', { name: 'Its offset from ATM: ATM + 2' }))
    const row = within(screen.getByRole('group', { name: 'Leg 3' }))
    expect(row.getByLabelText('Strike')).toHaveValue('chain')
    expect(row.getByLabelText('Strikes from ATM')).toHaveValue('2')
    expect(row.getByText(`Picked at ${PICKED_ON.replace('T', ' ')}`)).toBeInTheDocument()
  })
})
