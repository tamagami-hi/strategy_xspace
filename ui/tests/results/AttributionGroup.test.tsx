import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DAY, DETAIL } from './fixtures'
import { drawn, resetCharts } from './plotting'
import { RUN, runRoutes, VERSION, version, viewRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ATTRIBUTION = '/api/v1/analyses/g1'
const LISTED = { analysis_id: 'g1', adjustment_id: null, kind: 'attribution', status: 'done' }
const DONE = {
  id: 'g1',
  status: 'done',
  kind: 'attribution',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '1',
  starts_after_ts: null,
  summary: null,
  figures: ['attribution_stack'],
  tables: ['attribution_days', 'attribution_book'],
}
const STACK = { data: [{ type: 'bar', x: ['2026-10-26'], y: [5120.25] }], layout: { title: { text: 'Stack' } } }
const MADE_BEFORE = /^This split was made before the volatility of candle days was always our own/
const TIME_BEFORE = /This split was made when time was counted by the calendar alone/
const BY_THE_CLOCK = /^Time is counted by how much NIFTY usually moves in each stretch/
const AGAIN = 'Work out the profit split'
const NO_RATE = 'every held day with an option needs the risk-free rate in force'

function item(patch: object) {
  return { value: null, n: 2, ci: null, method: 'a method', params: {}, seed: null, unit: '₹', ...patch }
}

const REPORT = {
  status: 'complete',
  failed: [],
  missing: {},
  items: {
    'attribution.delta': item({ value: -1_250.5 }),
    'attribution.gamma': item({ value: -3_400 }),
    'attribution.theta': item({ value: 5_120.25 }),
    'attribution.vega': item({ needs: NO_RATE, n: 1, params: { time_by: { market_clock: 2 } } }),
    'attribution.execution': item({ value: -80 }),
    'attribution.residual': item({ value: 12 }),
    'attribution.unread': item({ value: 0 }),
    'attribution.residual_share': item({ value: 0.0125, unit: 'ratio' }),
    'attribution.coverage': item({ value: 0.98, unit: 'ratio', n: 400 }),
  },
}

function opened(routes: Record<string, unknown>, analyses: object[] = [LISTED], detail: object = {}) {
  const shown = renderAt(
    '/runs/r1',
    runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, ...detail, analyses }), ...routes } as never),
  )
  const group = async () => {
    await userEvent.click(await screen.findByRole('tab', { name: 'When it works' }))
    return screen.findByRole('region', { name: 'Where the profit came from' })
  }
  return { ...shown, group }
}

async function tileOf(group: HTMLElement, name: string) {
  const tile = await within(group).findByRole('group', { name })
  return tile.textContent ?? ''
}

describe("where the profit came from", () => {
  beforeEach(resetCharts)

  it('shows each part of the profit, unknown with its reason, and the stack, once the split is done', async () => {
    const { group } = opened({
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/report`]: json(REPORT),
      [`GET ${ATTRIBUTION}/figures/attribution_stack`]: json(STACK),
    })
    const found = await group()
    expect(await tileOf(found, 'From time decay (theta)')).toContain('₹5,120.25')
    expect(await tileOf(found, 'From movement (gamma)')).toContain('-₹3,400.00')
    expect(await tileOf(found, 'From direction (delta)')).toContain('-₹1,250.50')
    const vega = await tileOf(found, 'From volatility (vega)')
    expect(vega).toContain(`needs ${NO_RATE}`)
    expect(vega).not.toMatch(/₹/)
    expect(await tileOf(found, 'Share not explained')).toContain('1.25%')
    expect(await within(found).findByRole('img', { name: 'Where each day’s profit came from' })).toBeInTheDocument()
    expect(drawn.map((each) => each.label)).toContain('Where each day’s profit came from')
    expect(within(found).getByRole('link', { name: 'Open the profit split' })).toHaveAttribute('href', '/analyses/g1')
    expect(within(found).queryByRole('button', { name: 'Work out the profit split' })).not.toBeInTheDocument()
  })

  it('draws what was held in four charts, one for each unit, in place of one chart on one scale', async () => {
    const held = ['theta', 'delta', 'gamma', 'vega'].map((part) => `attribution_held_${part}`)
    const { group } = opened({
      [`GET ${ATTRIBUTION}`]: json({ ...DONE, figures: ['attribution_stack', ...held] }),
      [`GET ${ATTRIBUTION}/report`]: json(REPORT),
      ...Object.fromEntries(['attribution_stack', ...held].map((name) => [`GET ${ATTRIBUTION}/figures/${name}`, json(STACK)])),
    })
    const found = await group()
    await within(found).findByRole('img', { name: 'Volatility held (vega)' })
    expect(within(found).getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)).toEqual([
      'Where each day’s profit came from',
      'Time decay held (theta)',
      'Direction held (delta)',
      'Movement held (gamma)',
      'Volatility held (vega)',
    ])
  })

  it("still draws an older report's one chart of what was held", async () => {
    const { group } = opened({
      [`GET ${ATTRIBUTION}`]: json({ ...DONE, figures: ['attribution_stack', 'attribution_book'] }),
      [`GET ${ATTRIBUTION}/report`]: json(REPORT),
      [`GET ${ATTRIBUTION}/figures/attribution_stack`]: json(STACK),
      [`GET ${ATTRIBUTION}/figures/attribution_book`]: json(STACK),
    })
    expect(await within(await group()).findByRole('img', { name: 'What was held, through the run' })).toBeInTheDocument()
  })

  it('scores the adjustments against holding on beside the parts when the read gave them', async () => {
    const held = { 'holding.over_holding_on': item({ value: -9_750, n: 1, unit: 'paise' }) }
    const { group } = opened({
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/report`]: json({ ...REPORT, items: { ...REPORT.items, ...held } }),
    })
    const found = await group()
    const tile = await tileOf(found, 'An average adjustment against holding on')
    expect(tile).toContain('-₹97.50')
    expect(tile).toContain('over 1 adjustment')
  })

  it.each([
    ['a report from before it was read', {}],
    ['a run that made no adjustment', { 'holding.over_holding_on': item({ n: 0, unit: 'paise' }) }],
  ])('shows no holding-on tile for %s', async (_, held) => {
    const report = { ...REPORT, items: { ...REPORT.items, ...held } }
    const { group } = opened({ [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/report`]: json(report) })
    const found = await group()
    await tileOf(found, 'From time decay (theta)')
    expect(within(found).queryByRole('group', { name: 'An average adjustment against holding on' })).not.toBeInTheDocument()
  })

  it('says that the volatility of the minutes is our own when the split says so, and nothing in an older one', async () => {
    const vega = item({ value: 40, params: { sources: { minutes: 2 }, minutes_iv: 'own' } })
    const report = { ...REPORT, items: { ...REPORT.items, 'attribution.vega': vega } }
    const said = /On the days of minute candles the volatility is our own/
    const figure = { [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/figures/attribution_stack`]: json(STACK) }
    const now = opened({ ...figure, [`GET ${ATTRIBUTION}/report`]: json(report) })
    expect(await within(await now.group()).findByText(said)).toBeVisible()
    now.view.unmount()
    const older = opened({ ...figure, [`GET ${ATTRIBUTION}/report`]: json(REPORT) })
    const group = await older.group()
    expect(await tileOf(group, 'From direction (delta)')).toContain('-₹1,250.50')
    expect(within(group).queryByText(said)).toBeNull()
    expect(within(group).queryByRole('button', { name: 'Work out the profit split' })).toBeNull()
  })

  it('marks a split of candle days made before their volatility was our own, and offers to make it again', async () => {
    const vega = item({ value: 40, params: { sources: { seconds: 1, minutes: 2 } } })
    const asked = { analysis_id: 'g2', job_id: 'j2', starts_after_ts: null }
    const { sent, group } = opened({
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/report`]: json({ ...REPORT, items: { ...REPORT.items, 'attribution.vega': vega } }),
      'POST /api/v1/analyses': json(asked, 202),
    })
    const found = await group()
    expect(await within(found).findByText(MADE_BEFORE)).toBeVisible()
    await userEvent.click(within(found).getByRole('button', { name: 'Work out the profit split' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'attribution', parameters: {} })
  })

  it.each([
    ['by the clock', { market_clock: 2 }, BY_THE_CLOCK],
    ['by the clock but for the first days', { market_clock: 2, calendar: 3 }, /On 3 days it goes by the calendar: within an expiry day, and where that is not known/],
    ['by the calendar', { calendar: 2 }, /^Time is counted by the calendar, a night like trading hours/],
  ])('says that the time was counted %s, and offers nothing', async (_, time_by, said) => {
    const vega = item({ value: 40, params: { time_by } })
    const report = { ...REPORT, items: { ...REPORT.items, 'attribution.vega': vega } }
    const { group } = opened({ [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/report`]: json(report) })
    const found = await group()
    expect(await within(found).findByText(said)).toBeVisible()
    expect(within(found).queryByRole('button', { name: AGAIN })).toBeNull()
  })

  it('offers to make a split again whose time went by the calendar alone, once also where its volatility was older', async () => {
    const asked = async (params: object) => {
      const report = { ...REPORT, items: { ...REPORT.items, 'attribution.vega': item({ value: 40, params }) } }
      const { group, view } = opened({ [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/report`]: json(report) })
      const found = await group()
      expect(await within(found).findByText(TIME_BEFORE)).toBeVisible()
      expect(within(found).getAllByRole('button', { name: AGAIN })).toHaveLength(1)
      view.unmount()
    }
    await asked({})
    await asked({ sources: { minutes: 2 } })
  })

  it('offers nothing for an older split of another index, whose time still goes by the calendar', async () => {
    const other = version('intraday')
    const spec = { ...other.spec, underlying: { type: 'index', name: 'BANKNIFTY' } }
    const report = json({ ...REPORT, items: { ...REPORT.items, 'attribution.vega': item({ value: 40 }) } })
    const { group } = opened({ [VERSION]: json({ ...other, spec }), [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/report`]: report })
    const found = await group()
    expect(await within(found).findByText(/^Time is counted by the calendar, a night like trading hours/)).toBeVisible()
    expect(within(found).queryByText(TIME_BEFORE)).toBeNull()
    expect(within(found).queryByRole('button', { name: AGAIN })).toBeNull()
  })

  it('names in words why the days of the report are unknown', async () => {
    const said = { unknown_days: { no_risk_free_rate: 397, no_market_data: 1 } }
    const unknown = item({ n: 0, params: { reason: '398 days are unknown', ...said } })
    const report = { ...REPORT, items: { ...REPORT.items, 'attribution.delta': unknown } }
    const { group } = opened({ [`GET ${ATTRIBUTION}`]: json(DONE), [`GET ${ATTRIBUTION}/report`]: json(report) })
    const found = await group()
    const why =
      "Why days are unknown: 397 days, no risk-free rate is entered for the day; 1 day, the day's per-second data would not open."
    expect(await within(found).findByText(why)).toBeInTheDocument()
  })

  it('says the attribution is being worked out while it is queued, with when it starts', async () => {
    const queued = { ...DONE, status: 'queued', starts_after_ts: Date.parse('2026-10-19T15:40:00+05:30') }
    const { group } = opened({ [`GET ${ATTRIBUTION}`]: json(queued) }, [{ ...LISTED, status: 'queued' }])
    const found = await group()
    expect(
      await within(found).findByText('Working out the profit split: analysis queued, starts after 15:40'),
    ).toBeInTheDocument()
    expect(within(found).queryByRole('group')).not.toBeInTheDocument()
  })

  it('offers a view with no attribution, as every older run has, to work it out', async () => {
    const asked = { analysis_id: 'g2', job_id: 'j2', starts_after_ts: null }
    const { sent, group } = opened({ 'POST /api/v1/analyses': json(asked, 202) }, [])
    const found = await group()
    expect(within(found).getByText('No profit split has been worked out for this view.')).toBeInTheDocument()
    await userEvent.click(within(found).getByRole('button', { name: 'Work out the profit split' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'attribution', parameters: {} })
    expect(await within(found).findByText('analysis requested')).toBeInTheDocument()
  })

  it('offers a grantee no request', async () => {
    const { group } = opened({}, [], { shared_by: 'ben' })
    const found = await group()
    expect(within(found).getByText('No profit split has been worked out for this view.')).toBeInTheDocument()
    expect(within(found).queryByRole('button', { name: 'Work out the profit split' })).not.toBeInTheDocument()
  })

  it('reads nothing of the attribution while the run page shows its overview', async () => {
    const own = '/api/v1/analyses/of-this-test-alone'
    const { sent } = opened({ [`GET ${own}`]: json(DONE), [`GET ${own}/report`]: json(REPORT) }, [
      { ...LISTED, analysis_id: 'of-this-test-alone' },
    ])
    await screen.findByRole('tab', { name: 'Summary' })
    await screen.findByRole('region', { name: 'Profit so far, day by day' })
    expect(sent.filter((each) => each.path.startsWith(own))).toEqual([])
  })
})

const KEPT_ROW = {
  gross_pnl: 10_000,
  delta: 6_000,
  gamma: -1_000,
  theta: 3_000,
  vega: 1_000,
  execution: 500,
  residual: 500,
  unread: 0,
  pct_slippage: null,
  charges: 300,
  net_pnl: 9_700,
  reads: 9,
  reads_unknown: 1,
  longest_step_seconds: 300,
  risk_free_rate_id: 7,
  unknown: null,
  source: 'seconds',
  time_by: 'market_clock',
}
const DAYS_TABLE = {
  name: 'attribution_days',
  rows: [
    { ...KEPT_ROW, date: '2026-10-19' },
    { ...KEPT_ROW, date: '2026-10-20', delta: 90_000, gross_pnl: 94_000 },
    { ...KEPT_ROW, date: '2026-10-21', source: 'minutes' },
  ],
}
const SECONDS_TABLE = { ...DAYS_TABLE, rows: DAYS_TABLE.rows.map((row) => ({ ...row, source: 'seconds' })) }
const OLDER_ROWS = SECONDS_TABLE.rows.map((row) => Object.fromEntries(Object.entries(row).filter(([name]) => name !== 'time_by')))
const ADJUSTED_DAYS = [
  { ...DAY, date: '2026-10-19' },
  { ...DAY, date: '2026-10-20', kept: false, removed_by: 'dte' },
  { ...DAY, date: '2026-10-21' },
]

describe("an adjustment's profit split", () => {
  beforeEach(resetCharts)

  it("keeps the run's one attribution to the adjustment's own days and asks for nothing more", async () => {
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}/daily?adjustment=a1`]: json({ view: 'a1', days: ADJUSTED_DAYS }),
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/tables/attribution_days`]: json(SECONDS_TABLE),
    }
    const { sent, group } = opened(adjusted, [LISTED], { current_adjustment_id: 'a1' })
    const found = await group()
    expect(await tileOf(found, 'From direction (delta)')).toContain('₹120.00')
    expect(await tileOf(found, 'From time decay (theta)')).toContain('₹60.00')
    expect(await tileOf(found, 'Share not explained')).toContain('5%')
    expect(within(found).getByText(/kept to this view's 2 days/)).toBeInTheDocument()
    expect(within(found).getByRole('link', { name: 'Open the profit split' })).toHaveAttribute('href', '/analyses/g1')
    expect(within(found).queryByRole('button', { name: 'Work out the profit split' })).not.toBeInTheDocument()
    expect(sent.filter((each) => each.method === 'POST')).toEqual([])
    expect(sent.some((each) => each.path === `${ATTRIBUTION}/report`)).toBe(false)
  })

  it.each([
    ['says whose volatility its candle days stand on', { minutes: 1, seconds: 2 }, 'own', /^On the days of minute candles the volatility is our own/],
    ['marks candle days split before it was ours', { minutes: 1, seconds: 2 }, undefined, MADE_BEFORE],
  ])('%s', async (_, sources, minutesIv, said) => {
    const vega = item({ value: 40, params: { sources, minutes_iv: minutesIv } })
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}/daily?adjustment=a1`]: json({ view: 'a1', days: ADJUSTED_DAYS }),
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/tables/attribution_days`]: json(DAYS_TABLE),
      [`GET ${ATTRIBUTION}/report`]: json({ ...REPORT, items: { ...REPORT.items, 'attribution.vega': vega } }),
    }
    const { group } = opened(adjusted, [LISTED], { current_adjustment_id: 'a1' })
    expect(await within(await group()).findByText(said)).toBeVisible()
  })

  it.each([
    ['says by what the time of its own days was counted', SECONDS_TABLE.rows, BY_THE_CLOCK, 0],
    ['offers to make an older split again', OLDER_ROWS, TIME_BEFORE, 1],
  ])('%s without reading the report', async (_, rows, said, buttons) => {
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}/daily?adjustment=a1`]: json({ view: 'a1', days: ADJUSTED_DAYS }),
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/tables/attribution_days`]: json({ ...DAYS_TABLE, rows }),
    }
    const { sent, group } = opened(adjusted, [LISTED], { current_adjustment_id: 'a1' })
    const found = await group()
    expect(await within(found).findByText(said)).toBeVisible()
    expect(within(found).queryAllByRole('button', { name: AGAIN })).toHaveLength(buttons)
    expect(sent.some((each) => each.path === `${ATTRIBUTION}/report`)).toBe(false)
  })

  it('says nothing of the time and offers nothing when the adjustment keeps no day with a trade', async () => {
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}/daily?adjustment=a1`]: json({ view: 'a1', days: ADJUSTED_DAYS.map((day) => ({ ...day, kept: false })) }),
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/tables/attribution_days`]: json(SECONDS_TABLE),
    }
    const { group } = opened(adjusted, [LISTED], { current_adjustment_id: 'a1' })
    const found = await group()
    expect(await within(found).findByText(/kept to this view's 0 days/)).toBeInTheDocument()
    expect(within(found).queryByText(/Time is counted|time was counted/)).toBeNull()
    expect(within(found).queryByRole('button', { name: AGAIN })).toBeNull()
  })

  it("names why the adjustment's days are unknown when no day was read", async () => {
    const unread = { ...KEPT_ROW, delta: null, gamma: null, theta: null, vega: null, execution: null, residual: null }
    const rows = DAYS_TABLE.rows.map((row) => ({ ...row, ...unread, unread: null, reads: 0, reads_unknown: 0, unknown: 'no_risk_free_rate' }))
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      [`GET ${RUN}/daily?adjustment=a1`]: json({ view: 'a1', days: ADJUSTED_DAYS }),
      [`GET ${ATTRIBUTION}`]: json(DONE),
      [`GET ${ATTRIBUTION}/tables/attribution_days`]: json({ ...DAYS_TABLE, rows }),
    }
    const { group } = opened(adjusted, [LISTED], { current_adjustment_id: 'a1' })
    const found = await group()
    const why = 'Why days are unknown: 2 days, no risk-free rate is entered for the day.'
    expect(await within(found).findByText(why)).toBeInTheDocument()
  })

  it("offers the run's attribution, never one of the adjustment's own, when the run has none", async () => {
    const asked = { analysis_id: 'g2', job_id: 'j2', starts_after_ts: null }
    const adjusted = {
      ...viewRoutes('a1', 500, 2),
      'POST /api/v1/analyses': json(asked, 202),
    }
    const { sent, group } = opened(adjusted, [], { current_adjustment_id: 'a1' })
    const found = await group()
    await userEvent.click(within(found).getByRole('button', { name: 'Work out the profit split' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'attribution', parameters: {} })
  })
})
