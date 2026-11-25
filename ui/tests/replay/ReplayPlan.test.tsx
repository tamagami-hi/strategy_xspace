import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { state, stubFrames } from './fixtures'
import { DAY, PATH, PICKING, pickTheStraddle, pressWatch, replayRoutes, sender, streamOf } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const LATER = '2026-10-30'

function plan(id: number, name: string, from: string) {
  return {
    id,
    name,
    instrument_kind: 'index_option',
    per_order_paise: 2000,
    pct: null,
    pct_ppb: null,
    cap_paise: null,
    effective_from: from,
    source: 'entered by the admin',
    verified: false,
    verified_ts: null,
    note: '',
  }
}

const SPEC = {
  underlying: { type: 'index', name: 'NIFTY' },
  strategy_type: { type: 'intraday' },
  legs: [{ instrument: { type: 'option' } }],
}
const PLANS = {
  ...PICKING,
  'GET /api/v1/strategies/s1/versions/3': json({ version: 3, spec: SPEC }),
  'GET /api/v1/strategies/s1/versions/2': json({ version: 2, spec: SPEC }),
  'GET /api/v1/brokerage-plans': json({ items: [plan(9, 'the late plan', LATER), plan(7, 'the flat plan', '2026-01-01')] }),
}
const RUN = {
  id: 'run1',
  name: 'straddle Oct',
  strategy: { id: 's1', name: 'straddle', version: 2 },
  date_from: '2026-10-19',
  date_to: '2026-10-29',
  fill_model: 'next_touch',
  fill_delay_seconds: 1,
  capital_paise: 50_000_000,
  brokerage_plan_id: 9,
  status: 'done',
  current_adjustment_id: null,
  days_done: 7,
  days_total: 7,
  shared_by: null,
  error: null,
  job: null,
}
const LATE_NOTE = `the late plan has no row in force for index options in the range, so brokerage, GST and every net figure read unknown on their fills. Choose a plan in force from ${DAY}, or none (excl. brokerage).`
const LATE_CAUSE = `Brokerage unknown on 4 fills on ${DAY}: the late plan has no row in force for index options before ${LATER}`

async function choosePlan(id: string) {
  await screen.findByRole('option', { name: /the late plan/ })
  await userEvent.selectOptions(screen.getByLabelText('Brokerage plan'), id)
}

describe('a brokerage plan in the replay', () => {
  it('offers the plans run setup offers once a strategy is picked, and sends the one chosen', async () => {
    const { sent } = renderAt(PATH, replayRoutes(PLANS))
    await screen.findByRole('option', { name: /2026-10-29/ })
    expect(screen.queryByLabelText('Brokerage plan')).toBeNull()
    await pickTheStraddle()
    await choosePlan('7')
    const offered = screen.getAllByRole('option').map((option) => option.textContent)
    expect(offered).toEqual(
      expect.arrayContaining([
        'none (excl. brokerage)',
        `the late plan, index_option, from ${LATER}`,
        'the flat plan, index_option, from 2026-01-01',
      ]),
    )
    expect(screen.queryByText(/has no row/)).toBeNull()
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    expect(changes(sent)[0].body).toMatchObject({ strategy: { strategy_id: 's1', strategy_version: 3, brokerage_plan_id: 7 } })
    expect(screen.getByRole('group', { name: 'Charges' })).toHaveTextContent('0 fills · brokerage by the flat plan')
    expect(screen.getByRole('group', { name: 'Charges' })).not.toHaveTextContent('excl. brokerage')
    expect(screen.getByText(`Watching ${DAY}, NIFTY, with straddle, version 3, brokerage by the flat plan`)).toBeInTheDocument()
  })

  it('names a plan with no row for the day, and still watches it', async () => {
    renderAt(PATH, replayRoutes(PLANS))
    await pickTheStraddle()
    await choosePlan('9')
    expect(await screen.findByRole('note')).toHaveTextContent(LATE_NOTE)
    expect(screen.getByRole('button', { name: 'Watch the day' })).toBeEnabled()
    await choosePlan('')
    expect(screen.queryByText(/has no row/)).toBeNull()
  })

  it("attaches a run's plan with its strategy, named and warned of for the day", async () => {
    const { sent } = renderAt(`${PATH}&run=run1`, replayRoutes({ ...PLANS, 'GET /api/v1/runs/run1': json(RUN) }))
    await screen.findByText("Attaches the run's strategy: straddle, version 2, with its brokerage plan, the late plan")
    expect(await screen.findByRole('note')).toHaveTextContent(LATE_NOTE)
    await pressWatch()
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toMatchObject({ strategy: { strategy_id: 's1', strategy_version: 2, brokerage_plan_id: 9 } })
  })

  it("names why the day's net figures are unknown, and says excl. brokerage only when the summary does", async () => {
    const frames = stubFrames()
    renderAt(PATH, replayRoutes(PLANS))
    await pickTheStraddle()
    await choosePlan('9')
    await pressWatch()
    await screen.findByRole('timer', { name: 'Replay clock' })
    const unknown = {
      causes: [
        {
          part: 'brokerage',
          fills: 4,
          trades: 2,
          days: 1,
          first_day: DAY,
          last_day: DAY,
          no_plan_row: [{ plan: 'the late plan', instrument_kind: 'index_option', from: LATER }],
        },
      ],
      metrics: { net_pnl: [0], charges: [0] },
    }
    sender(streamOf(), frames)(
      ['state', state(3)],
      [
        'end',
        {
          summary: {
            net_pnl: { value: null, n: 2, unit: 'paise' },
            gross_pnl: { value: 12_345, n: 2, unit: 'paise' },
            labels: [],
          },
          unknown,
        },
      ],
    )
    const summary = screen.getByRole('status', { name: 'End of the day' })
    expect(summary).toHaveTextContent('Net P&L unknown')
    expect(summary).toHaveTextContent(LATE_CAUSE)
    expect(summary).not.toHaveTextContent('excl. brokerage')
  })
})
