import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { BookChargesShown } from '../../src/api/types/book'
import { json } from '../pages/admin/serve'
import { LOT } from '../support/standIns'
import { bookOf, leg, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const CHARGES_PATH = '/api/v1/replays/r1/book/charges'
const PLANS_PATH = '/api/v1/brokerage-plans'

function charged(shown: Partial<BookChargesShown> = {}) {
  const charges = { plan_id: null, plan: null, charges_paise: 3_010, net_paise: 73_040, unknown: [], unverified: true, ...shown }
  return bookOf(0, [leg()], { charges })
}

function plan(id: number, name: string) {
  return { id, name, instrument_kind: 'index_option', per_order_paise: 2_000, pct: null, pct_ppb: null, cap_paise: null, effective_from: '2026-01-01', source: 'entered by the admin', verified: false, verified_ts: null, note: '' }
}

function figure(name: string) {
  return screen.getByRole('group', { name })
}

async function positions(routes = simRoutes()) {
  const shown = await simulate(routes, simState(0, bookOf(0, [leg()])))
  await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
  return shown
}

function chargesSent(sent: { method: string; path: string; body: unknown }[]) {
  return sent.filter((each) => each.method === 'PUT' && each.path === CHARGES_PATH).map((each) => each.body)
}

describe('the manual book’s charges', () => {
  it('reads its total as gross at LTP, with the charges off and no plan read', async () => {
    const { sent } = await positions()
    expect(figure('Total')).toHaveTextContent('gross at LTP')
    expect(screen.getByRole('checkbox', { name: 'Show charges' })).not.toBeChecked()
    expect(screen.queryByRole('group', { name: 'Charges' })).not.toBeInTheDocument()
    expect(screen.queryByRole('combobox', { name: 'Brokerage plan' })).not.toBeInTheDocument()
    expect(sent.some((each) => each.path === PLANS_PATH)).toBe(false)
  })

  it('names the lot size that stands in for a day without its own', async () => {
    await simulate(simRoutes(), simState(0, bookOf(0, [leg()], { stand_ins: [LOT] })))
    await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
    expect(screen.getByRole('note', { name: 'Lot sizes and charges that stand in' })).toHaveTextContent(LOT)
  })

  it('names no stand-in on a day with rows of its own', async () => {
    await positions()
    expect(screen.queryByRole('note', { name: 'Lot sizes and charges that stand in' })).toBeNull()
  })

  it('turns the charges on, shows them and the net, and charges a chosen brokerage plan', async () => {
    const routes = simRoutes({
      [`PUT ${CHARGES_PATH}`]: (body) => json(charged((body as { brokerage_plan_id?: number }).brokerage_plan_id === 7 ? { plan_id: 7, plan: 'Flat', charges_paise: 5_370, net_paise: 70_680 } : {}))(body),
      [`GET ${PLANS_PATH}`]: json({ items: [plan(7, 'Flat')] }),
    })
    const { sent } = await positions(routes)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Show charges' }))
    await waitFor(() => expect(figure('Charges')).toHaveTextContent('₹30.10'))
    expect(chargesSent(sent)).toEqual([{ on: true }])
    expect(figure('Net')).toHaveTextContent('₹730.40')
    expect(figure('Charges')).toHaveTextContent('excl. brokerage')
    expect(screen.getByRole('checkbox', { name: 'Show charges' })).toBeChecked()
    const choose = await screen.findByRole('combobox', { name: 'Brokerage plan' })
    await screen.findByRole('option', { name: /Flat/ })
    await userEvent.selectOptions(choose, '7')
    await waitFor(() => expect(figure('Charges')).toHaveTextContent('₹53.70'))
    expect(chargesSent(sent)).toEqual([{ on: true }, { on: true, brokerage_plan_id: 7 }])
    expect(figure('Net')).toHaveTextContent('₹706.80')
  })

  it('names why the charges are unknown, and leaves the net unknown with them', async () => {
    const unknown = charged({ plan_id: 7, plan: 'Flat', charges_paise: null, net_paise: null, unknown: ['brokerage: Flat has no row in force for index options on 2026-10-29'] })
    await positions(simRoutes({ [`PUT ${CHARGES_PATH}`]: json(unknown), [`GET ${PLANS_PATH}`]: json({ items: [plan(7, 'Flat')] }) }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Show charges' }))
    await waitFor(() => expect(figure('Charges')).toHaveTextContent('brokerage: Flat has no row in force for index options on 2026-10-29'))
    expect(figure('Net')).toHaveTextContent('unknown')
  })

  it('marks the brokerage a floor and the net a ceiling when no freeze quantity is in force', async () => {
    const floored = charged({ plan_id: 7, plan: 'Flat', charges_paise: 5_370, net_paise: 70_680, unverified: false, brokerage_at_least: true })
    await positions(simRoutes({ [`PUT ${CHARGES_PATH}`]: json(floored), [`GET ${PLANS_PATH}`]: json({ items: [plan(7, 'Flat')] }) }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Show charges' }))
    await waitFor(() => expect(figure('Charges')).toHaveTextContent('brokerage at least, by Flat: no freeze quantity in force'))
    expect(figure('Net')).toHaveTextContent('at most')
  })

  it('turns the charges off again', async () => {
    const routes = simRoutes({ [`PUT ${CHARGES_PATH}`]: (body) => json((body as { on: boolean }).on ? charged() : bookOf(0, [leg()]))(body) })
    const { sent } = await positions(routes)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Show charges' }))
    await screen.findByRole('group', { name: 'Charges' })
    await userEvent.click(screen.getByRole('checkbox', { name: 'Show charges' }))
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Charges' })).not.toBeInTheDocument())
    expect(chargesSent(sent)).toEqual([{ on: true }, { on: false }])
  })
})
