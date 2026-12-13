import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as drawn from '../../src/simulator/payoffFigure'
import { json } from '../pages/admin/serve'
import { bookOf, simRoutes, simState, simulate } from './page'
import { CALL, MARGIN, MARGIN_KEY, PUT, payoffKey, payoffOf } from './payoff'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())
vi.mock('../../src/simulator/payoffFigure', async (actual) => {
  const real = await actual<typeof drawn>()
  return { ...real, payoffFigure: vi.fn(real.payoffFigure) }
})

function lastMtm() {
  const calls = vi.mocked(drawn.payoffFigure).mock.calls
  return calls[calls.length - 1]?.[2]
}

describe('the payoff chart’s MTM now', () => {
  beforeEach(() => {
    vi.mocked(drawn.payoffFigure).mockClear()
  })

  it('marks the included legs’ MTM, realised and open, not the whole book’s', async () => {
    const exited = { ...CALL, realised_paise: 5_000 }
    const book = bookOf(60, [exited, PUT], { realised_paise: 5_000, total_paise: 105_100 })
    const callOnly = payoffOf({ legs: payoffOf().legs.slice(0, 1) })
    const routes = simRoutes({ [payoffKey()]: json(payoffOf()), [payoffKey('&include=1')]: json(callOnly), [MARGIN_KEY]: json(MARGIN) })
    const opened = await simulate(routes)
    opened.send(['state', simState(60, book)])
    await screen.findByRole('tablist', { name: 'The analysis' })
    await waitFor(() => expect(lastMtm()).toBe(105_100))
    await userEvent.click(screen.getByRole('tab', { name: 'Positions' }))
    await userEvent.click(screen.getByRole('checkbox', { name: 'Include leg 2 in the payoff' }))
    await userEvent.click(screen.getByRole('tab', { name: 'Payoff' }))
    await waitFor(() => expect(lastMtm()).toBe(81_050))
  })

  it('marks nothing when an included leg’s MTM is unknown', async () => {
    const book = bookOf(60, [CALL, { ...PUT, mtm_paise: null }], { total_paise: null })
    const routes = simRoutes({ [payoffKey()]: json(payoffOf()), [MARGIN_KEY]: json(MARGIN) })
    const opened = await simulate(routes)
    opened.send(['state', simState(60, book)])
    await screen.findByRole('tablist', { name: 'The analysis' })
    await waitFor(() => expect(vi.mocked(drawn.payoffFigure)).toHaveBeenCalled())
    expect(lastMtm()).toBeNull()
  })
})
