import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DAY } from './fixtures'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const CANDLES_ALONE = "only the minute candles hold these days; this run reads the archive's seconds alone"
const FUTURES_ALONE = 'the minute candles of these days hold only its futures, and the strategy trades its cash'

function opened(notRun?: object[], cycles?: object[]) {
  const daily = { view: 'base', days: [DAY], ...(notRun && { not_run: notRun }), ...(cycles && { left_out_cycles: cycles }) }
  return renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/daily?adjustment=base`]: json(daily) }))
}

describe('the days a run left out for its data (PRJ-25)', () => {
  it('counts them with the reason and how to run them, and lists every date', async () => {
    opened([{ reason: 'only_candles', detail: CANDLES_ALONE, dates: ['2026-07-29', '2026-07-30', '2026-07-31'] }])
    const line = await screen.findByText(
      `3 days from 2026-07-29 to 2026-07-31 are not in this run: ${CANDLES_ALONE}. To run them too, tick “Run the days only the candles hold too, on minute candles” in run setup.`,
    )
    expect(screen.getByText('2026-07-29, 2026-07-30, 2026-07-31')).not.toBeVisible()
    await userEvent.click(line)
    expect(screen.getByText('2026-07-29, 2026-07-30, 2026-07-31')).toBeVisible()
  })

  it('names each reason apart, and one day by its date', async () => {
    opened([
      { reason: 'only_archive', detail: 'only the archive holds these days', dates: ['2026-10-30'] },
      { reason: 'other_instruments', detail: FUTURES_ALONE, dates: ['2026-10-28'] },
    ])
    expect(await screen.findByText(/^2026-10-30 is not in this run: only the archive holds these days\. To run it too, tick “Run the days only the archive holds too, per second” in run setup\.$/)).toBeInTheDocument()
    expect(screen.getByText(`2026-10-28 is not in this run: ${FUTURES_ALONE}.`)).toBeInTheDocument()
  })

  it('stands beside a position left out for an exit with no price, each in its own notice (ENG-18)', async () => {
    const cycle = { entered: '2026-10-28', legs: ['ce_short'], trades: [1], last_mark_paise: -130_650, last_mark_ts: null }
    opened([{ reason: 'only_archive', detail: 'only the archive holds these days', dates: ['2026-10-30'] }], [cycle])
    const position = await screen.findByRole('note', { name: 'Positions left out' })
    expect(position).toHaveTextContent('entered 2026-10-28, ce_short')
    expect(position).not.toHaveTextContent('2026-10-30')
    expect(screen.getByText(/^2026-10-30 is not in this run: only the archive holds these days\./)).toBeInTheDocument()
  })

  it('says when they could not be listed, and nothing when none was left', async () => {
    const detail = 'the days this run does not read could not be listed: no such folder'
    const { view } = opened([{ reason: 'unread', detail, dates: [] }])
    expect(await screen.findByText(`Days this run left out: ${detail}.`)).toBeInTheDocument()
    view.unmount()
    opened()
    expect(await screen.findByRole('tab', { name: 'Overview' })).toBeInTheDocument()
    expect(screen.queryByText(/not in this run/)).not.toBeInTheDocument()
  })
})
