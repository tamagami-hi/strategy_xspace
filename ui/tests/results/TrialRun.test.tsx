import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const GONE = json({ error: { code: 'not_found', message: 'not found' } }, 404)
const TRIAL = { ...DETAIL, sweep_id: 'sw1', analyses: [] }
const DAY_CURVE = json({ view: 'base', resolution: 'day', points: [{ date: '2026-10-19', equity_paise: -346903 }] })
const NO_LOG = "A sweep's trial keeps no event log; run these parameters as a single run to see it."
const EVENT = { ts: 1792381800000, date: '2026-10-19', kind: 'order', leg: 0, key: null, detail: { reason: 'entry' } }

function opened(detail: object, routes: object = {}) {
  return renderAt(
    '/runs/r1',
    runRoutes({
      [`GET ${RUN}`]: json(detail),
      [`GET ${RUN}/equity?adjustment=base`]: DAY_CURVE,
      [`GET ${RUN}/events?limit=500`]: GONE,
      [`GET ${RUN}/events?date=2026-10-19&limit=500`]: GONE,
      ...routes,
    } as never),
  )
}

async function tab(name: string, region = name) {
  await userEvent.click(await screen.findByRole('tab', { name }))
  return screen.findByRole('region', { name: region })
}

describe("a sweep's trial on the run page", () => {
  it('draws the equity from its days and reads no error', async () => {
    opened(TRIAL)
    const equity = await screen.findByRole('region', { name: 'Profit so far, day by day' })
    expect(await within(equity).findByRole('img', { name: 'Equity' })).toBeInTheDocument()
    expect(within(equity).queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says it keeps no event log, where a run would read its events', async () => {
    opened(TRIAL)
    const events = await tab('Events')
    expect(await within(events).findByText(NO_LOG)).toBeInTheDocument()
    expect(within(events).queryByRole('alert')).not.toBeInTheDocument()
    expect(within(events).queryByRole('table', { name: 'Events' })).not.toBeInTheDocument()
  })

  it("says a trade's why was not logged rather than unknown", async () => {
    opened(TRIAL)
    await tab('Trades')
    expect(await screen.findByRole('cell', { name: "not logged: a sweep's trial keeps no event log" })).toBeInTheDocument()
  })

  it('says it was not attributed and offers to work it out', async () => {
    opened(TRIAL)
    const group = await tab('Performance', 'Greek attribution')
    const note =
      "A sweep's trial is not analysed when its sweep ends, so it has no attribution: run these parameters as a single run, or ask for it here."
    expect(await within(group).findByText(note)).toBeInTheDocument()
    expect(within(group).getByRole('button', { name: 'Work out the attribution' })).toBeInTheDocument()
  })

  it('says it has no analysis because a trial is not analysed', async () => {
    opened(TRIAL)
    const statistics = await tab('Statistics')
    const note =
      "A sweep's trial is not analysed when its sweep ends, so it has no analysis: run these parameters as a single run, or ask for it here."
    expect(await within(statistics).findByText(note)).toBeInTheDocument()
  })
})

describe('a run that is no trial', () => {
  it('still lists its events', async () => {
    opened(DETAIL, { [`GET ${RUN}/events?limit=500`]: json({ items: [EVENT], next_cursor: null, total: 1 }) })
    const events = await tab('Events')
    expect(await within(events).findByRole('table', { name: 'Events' })).toBeInTheDocument()
    expect(within(events).queryByText(NO_LOG)).not.toBeInTheDocument()
  })

  it('keeps a failed read of its events an error', async () => {
    opened(DETAIL)
    const events = await tab('Events')
    expect(await within(events).findByRole('alert')).toHaveTextContent('not found')
    expect(within(events).queryByText(NO_LOG)).not.toBeInTheDocument()
  })
})
