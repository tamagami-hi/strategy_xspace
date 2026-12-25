import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { RUN, runRoutes } from './serveRun'
import { openPart, openTab } from './tabs'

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

async function events() {
  await openPart('Events')
  return screen.findByRole('region', { name: 'Events' })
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
    const log = await events()
    expect(await within(log).findByText(NO_LOG)).toBeInTheDocument()
    expect(within(log).queryByRole('alert')).not.toBeInTheDocument()
    expect(within(log).queryByRole('table', { name: 'Events' })).not.toBeInTheDocument()
  })

  it("says a trade's why was not logged rather than unknown", async () => {
    opened(TRIAL)
    await openTab('Trades')
    await userEvent.click(await screen.findByRole('button', { name: /show its legs$/ }))
    expect(await screen.findByRole('cell', { name: "not logged: a sweep's trial keeps no event log" })).toBeInTheDocument()
  })

  it('says it was not attributed and offers to work it out', async () => {
    opened(TRIAL)
    await openTab('When it works')
    const group = await screen.findByRole('region', { name: 'Where the profit came from' })
    const note =
      "A sweep's trial is not analysed when its sweep ends, so it has no profit split: run these parameters as a single run, or ask for it here."
    expect(await within(group).findByText(note)).toBeInTheDocument()
    expect(within(group).getByRole('button', { name: 'Work out the profit split' })).toBeInTheDocument()
  })

  it('says it has no analysis because a trial is not analysed', async () => {
    opened(TRIAL)
    await openTab('All figures')
    const analyses = await screen.findByRole('region', { name: 'Analyses' })
    const note =
      "A sweep's trial is not analysed when its sweep ends, so it has no analysis: run these parameters as a single run, or ask for it here."
    expect(await within(analyses).findByText(note)).toBeInTheDocument()
  })
})

describe('a run that is no trial', () => {
  it('still lists its events', async () => {
    opened(DETAIL, { [`GET ${RUN}/events?limit=500`]: json({ items: [EVENT], next_cursor: null, total: 1 }) })
    const log = await events()
    expect(await within(log).findByRole('table', { name: 'Events' })).toBeInTheDocument()
    expect(within(log).queryByText(NO_LOG)).not.toBeInTheDocument()
  })

  it('keeps a failed read of its events an error', async () => {
    opened(DETAIL)
    const log = await events()
    expect(await within(log).findByRole('alert')).toHaveTextContent('not found')
    expect(within(log).queryByText(NO_LOG)).not.toBeInTheDocument()
  })
})
