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

  it('lists each refused order with its second and the refusal’s words, among the fills (Q127)', async () => {
    const routes = simRoutes({ [payoffKey()]: json(payoffOf()), [MARGIN_KEY]: json(MARGIN) })
    const { send } = await simulate(routes)
    const refused = [
      {
        ts: at(90),
        instrument: { key: 'OPT:NFO:NIFTY:2026-11-03:2600000:CE', underlying: 'NIFTY', kind: 'CE' as const, expiry: '2026-11-03', strike_paise: 2_600_000 },
        side: 'buy' as const,
        lots: 2,
        code: 'not_in_day',
        words: 'strike 26000 is not on the day’s chain',
      },
      {
        ts: at(30),
        instrument: { key: 'FUT:NFO:NIFTY:2026-11-24', underlying: 'NIFTY', kind: 'FUT' as const, expiry: '2026-11-24', strike_paise: null },
        side: 'sell' as const,
        lots: 1,
        code: 'no_future',
        words: 'the replay’s day holds no future',
      },
    ]
    send(['state', simState(120, bookOf(120, [CALL_OUT], { realised_paise: 76_050, refused }))])
    await userEvent.click(await screen.findByRole('tab', { name: 'Activity' }))
    const list = await screen.findByRole('list', { name: 'Activity' })
    const lines = within(list).getAllByRole('listitem').map((item) => item.textContent)
    expect(lines).toEqual([
      '09:15:30Refused: sell 1 lot of NIFTY future 2026-11-24: the replay’s day holds no future',
      '09:16:00Sold 1 lot of NIFTY 25,000 CE 2026-11-03 at ₹101.70',
      '09:16:30Refused: buy 2 lots of NIFTY 26,000 CE 2026-11-03: strike 26000 is not on the day’s chain',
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
