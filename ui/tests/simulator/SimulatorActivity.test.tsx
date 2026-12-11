import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { at } from '../replay/fixtures'
import { bookOf, simRoutes, simState, simulate } from './page'
import { CALL, MARGIN, MARGIN_KEY, PUT, STRADDLE, payoffKey, payoffOf } from './payoff'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const CALL_OUT = {
  ...CALL,
  lots: 0,
  quantity: 0,
  mtm_paise: 0,
  exits: [{ ts: at(120), lots: 1, quantity: 65, price_paise: 9_000, realised_paise: 76_050 }],
  realised_paise: 76_050,
}

describe('the simulator activity and charts', () => {
  it('lists each fill and exit with its second, in time order', async () => {
    const routes = simRoutes({ [payoffKey()]: json(payoffOf()), [MARGIN_KEY]: json(MARGIN) })
    const { send } = await simulate(routes)
    send(['state', simState(120, bookOf(120, [CALL_OUT, PUT], { realised_paise: 76_050 }))])
    await userEvent.click(await screen.findByRole('tab', { name: 'Activity' }))
    const list = await screen.findByRole('list', { name: 'Activity' })
    const lines = within(list).getAllByRole('listitem').map((item) => item.textContent)
    expect(lines).toEqual([
      '09:16:00Sold 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹101.70',
      '09:16:00Sold 1 lot of NIFTY 25,000 PE 2026-11-03 at ₹98.70',
      '09:17:00Bought 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹90.00, realised ₹760.50',
    ])
  })

  it('draws the book’s MTM as the second moves, the underlying’s chart, or both', async () => {
    const routes = simRoutes({ [payoffKey()]: json(payoffOf()), [MARGIN_KEY]: json(MARGIN) })
    const { send } = await simulate(routes)
    send(['state', simState(60, STRADDLE)])
    await userEvent.click(await screen.findByRole('tab', { name: 'Charts' }))
    const show = await screen.findByRole('combobox', { name: 'Show' })
    await userEvent.selectOptions(show, 'The book’s MTM')
    expect(await screen.findByRole('img', { name: 'The book’s MTM' })).toBeInTheDocument()
    await userEvent.selectOptions(show, 'Both')
    await waitFor(() => expect(screen.getByRole('img', { name: 'The book’s MTM' })).toBeInTheDocument())
    expect(screen.getByRole('region', { name: 'Chart 1' })).toBeInTheDocument()
  })
})
