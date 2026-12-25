import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { NO_TRADE_FILTERS } from '../../src/api/queries/results'
import { writeKept } from '../../src/pages/shell/kept'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { resetCharts } from './plotting'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const MARGIN = '/api/v1/analyses/m1'
const LABEL = 'exchange margin, latest published parameters, no broker add-ons'
const LISTED = { analysis_id: 'm1', adjustment_id: null, kind: 'margin', status: 'done' }
const CAPITAL = 5_000_000
const DONE = {
  id: 'm1',
  status: 'done',
  kind: 'margin',
  subject_kind: 'run',
  subject_ids: ['r1'],
  adjustment_id: null,
  parameters: {},
  seed: '1',
  starts_after_ts: null,
  summary: null,
  figures: ['margin_stack'],
  tables: ['margin_days', 'margin_files'],
}
const NEEDS_DAYS = "every held day's margin"
const NO_FILE = '1 with no SPAN file in force; SPAN files are stored from 2026-09-01 to 2026-11-27'

function item(patch: object) {
  return { value: null, n: 2, ci: null, method: 'a method', params: { label: LABEL }, seed: null, unit: 'ratio', ...patch }
}

function report(items: Record<string, object>) {
  return { status: 'complete', failed: [], missing: {}, items }
}

const KNOWN = report({
  'margin.peak_margin': item({
    value: 72_800,
    unit: '₹',
    params: { label: LABEL, reading: 'reached on 2026-10-28 at 09:20:03' },
  }),
  'margin.peak_margin_share_of_capital': item({ value: 1.456 }),
  'margin.days_margin_above_capital': item({ value: 1, unit: 'days' }),
  'margin.return_on_peak_margin': item({ value: -0.0476 }),
  'margin.days_held': item({ value: 2, unit: 'days' }),
  'margin.days_unknown': item({ value: 0, unit: 'days', params: { days_by_reason: {} } }),
})

const UNREAD = report({
  'margin.peak_margin': item({ unit: '₹', n: 1, needs: NEEDS_DAYS }),
  'margin.peak_margin_share_of_capital': item({ n: 1, needs: NEEDS_DAYS }),
  'margin.days_margin_above_capital': item({ unit: 'days', n: 1, needs: NEEDS_DAYS }),
  'margin.return_on_peak_margin': item({ n: 1, needs: NEEDS_DAYS }),
  'margin.days_held': item({ value: 2, unit: 'days' }),
  'margin.days_unknown': item({ value: 1, unit: 'days', params: { reading: NO_FILE } }),
})

const LEFT_OUT = 'over 1 of 2 held days, leaving out 2026-10-28'
const WHOLE_NET =
  "the view's whole net P&L over the peak margin of 1 of 2 held days, leaving out 2026-10-28; " +
  'the days left out could only raise the peak, so the true gain is nearer zero'

function knownItem(patch: object) {
  return item({ n: 1, params: { label: LABEL, reading: LEFT_OUT, held_days: 2, left_out: ['2026-10-28'] }, ...patch })
}

const PART_KNOWN = report({
  ...UNREAD.items,
  'margin.peak_margin_known_days': knownItem({ value: 70_000, unit: '₹' }),
  'margin.peak_margin_share_of_capital_known_days': knownItem({ value: 1.4 }),
  'margin.return_on_peak_margin_known_days': knownItem({ value: -0.0495, params: { label: LABEL, reading: WHOLE_NET } }),
})

function opened(routes: Record<string, unknown>, capital: number | null = CAPITAL, status = 'done') {
  const listed = { ...LISTED, status }
  const shown = renderAt(
    '/runs/r1',
    runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: capital, analyses: [listed] }), ...routes } as never),
  )
  return { ...shown, group: marginGroup }
}

async function marginGroup() {
  await userEvent.click(await screen.findByRole('tab', { name: 'Costs and margin' }))
  return screen.findByRole('region', { name: 'Margin used' })
}

async function tileOf(group: HTMLElement, name: string) {
  const tile = await within(group).findByRole('group', { name })
  return tile.textContent ?? ''
}

describe("a run's margin group", () => {
  beforeEach(resetCharts)

  it('shows the peak with its moment, its share of the capital and both gains once the margin is done', async () => {
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(KNOWN) })
    const found = await group()
    expect(found).toHaveTextContent(LABEL)
    expect(await tileOf(found, 'Peak margin used')).toContain('₹72,800.00')
    expect(await tileOf(found, 'Peak margin used')).toContain('reached on 2026-10-28 at 09:20:03')
    expect(await tileOf(found, 'Share of the capital entered')).toContain('146%')
    expect(await tileOf(found, 'Days above the capital entered')).toContain('1 day')
    expect(await tileOf(found, 'Gain on capital')).toContain('-6.94%')
    expect(await tileOf(found, 'Gain on capital')).toContain('excl. brokerage')
    expect(await tileOf(found, 'Gain on peak margin')).toContain('-4.76%')
    expect(within(found).queryByText(/Margin unknown/)).not.toBeInTheDocument()
    expect(within(found).queryByRole('button', { name: 'Work out the margin' })).not.toBeInTheDocument()
  })

  it("says which days each figure covers, the view's own, with a trade filter left on in the Trades tab", async () => {
    writeKept('run:r1:base:trades:filters', { ...NO_TRADE_FILTERS, weekdays: ['mon'] })
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(KNOWN) })
    const found = await group()
    expect(await tileOf(found, 'Peak margin used')).toContain('reached on 2026-10-28 at 09:20:03; over 2 held days')
    expect(await tileOf(found, 'Share of the capital entered')).toContain('over 2 held days')
    expect(await tileOf(found, 'Days above the capital entered')).toContain('of 2 held days')
    const gain = await tileOf(found, 'Gain on capital')
    expect(gain).toContain('-6.94%')
    expect(gain).toContain("the net P&L excl. brokerage of the view's 7 days over the capital entered")
    expect(await tileOf(found, 'Gain on peak margin')).toContain("the net P&L of the view's 7 days over the peak margin")
  })

  it('says the margin is being worked out while it is queued, with when it starts', async () => {
    const queued = { ...DONE, status: 'queued', starts_after_ts: Date.parse('2026-10-19T15:40:00+05:30') }
    const { group } = opened({ [`GET ${MARGIN}`]: json(queued) }, CAPITAL, 'queued')
    const found = await group()
    expect(await within(found).findByText('Working out the margin: analysis queued, starts after 15:40')).toBeInTheDocument()
    expect(within(found).queryByRole('group')).not.toBeInTheDocument()
  })

  it('reads a margin the run lists as done from its report alone', async () => {
    const { sent, group } = opened({ [`GET ${MARGIN}/report`]: json(KNOWN) })
    expect(await tileOf(await group(), 'Peak margin used')).toContain('₹72,800.00')
    expect(sent.filter((each) => each.path === MARGIN)).toEqual([])
  })

  it('says the margin is being worked out while it runs', async () => {
    const { group } = opened({ [`GET ${MARGIN}`]: json({ ...DONE, status: 'running' }) }, CAPITAL, 'running')
    expect(await within(await group()).findByText('Working out the margin: analysis running')).toBeInTheDocument()
  })

  it('offers a view with no margin, as every older run has, to work it out', async () => {
    const asked = { analysis_id: 'm2', job_id: 'j2', starts_after_ts: null }
    const { sent } = renderAt(
      '/runs/r1',
      runRoutes({
        [`GET ${RUN}`]: json({ ...DETAIL, capital_paise: CAPITAL, analyses: [] }),
        'POST /api/v1/analyses': json(asked, 202),
      }),
    )
    const found = await marginGroup()
    expect(within(found).getByText('No margin has been worked out for this view.')).toBeInTheDocument()
    await userEvent.click(within(found).getByRole('button', { name: 'Work out the margin' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ subject_kind: 'run', subject_ids: ['r1'], kind: 'margin', parameters: {} })
    expect(await within(found).findByText('analysis requested')).toBeInTheDocument()
  })

  it('never shows a figure the held days with no file leave unknown, and says how many and from when files exist', async () => {
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(UNREAD) })
    const found = await group()
    const peak = await tileOf(found, 'Peak margin used')
    expect(peak).toContain(`needs ${NEEDS_DAYS}`)
    expect(peak).not.toMatch(/₹/)
    for (const name of ['Share of the capital entered', 'Days above the capital entered', 'Gain on peak margin']) {
      expect(await tileOf(found, name)).toContain(`needs ${NEEDS_DAYS}`)
    }
    expect(peak).toContain('over 2 held days')
    expect(await tileOf(found, 'Share of the capital entered')).toContain('the peak margin over the capital, over 2 held days')
    expect(await tileOf(found, 'Days above the capital entered')).toContain('of 2 held days')
    expect(await tileOf(found, 'Gain on capital')).toContain('-6.94%')
    expect(within(found).getByText(`Margin unknown on 1 day of 2 held days: ${NO_FILE}. A figure that needs those days stays unknown.`)).toBeInTheDocument()
  })

  it('gives the peak, its share and the gain over the held days with a margin, each with its count, beside the unknown figures', async () => {
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(PART_KNOWN) })
    const found = await group()
    const peak = await tileOf(found, 'Peak margin, known days')
    expect(peak).toContain('₹70,000.00')
    expect(peak).toContain(LEFT_OUT)
    expect(await tileOf(found, 'Share of the capital, known days')).toContain('140%')
    expect(await tileOf(found, 'Share of the capital, known days')).toContain(LEFT_OUT)
    const gain = await tileOf(found, "Gain on the known days' peak margin")
    expect(gain).toContain('-4.95%')
    expect(gain).toContain(WHOLE_NET)
    expect(await tileOf(found, 'Peak margin used')).toContain(`needs ${NEEDS_DAYS}`)
    expect(within(found).getByText(/Margin unknown on 1 day of 2 held days/)).toBeInTheDocument()
  })

  it('shows only the figures over every held day when every held day has its margin', async () => {
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(KNOWN) })
    const found = await group()
    expect(await tileOf(found, 'Peak margin used')).toContain('₹72,800.00')
    expect(within(found).queryByRole('group', { name: 'Peak margin, known days' })).not.toBeInTheDocument()
  })

  it('reads "needs capital" for the share and the gain on capital of a run with no capital', async () => {
    const uncapitalised = report({
      ...KNOWN.items,
      'margin.peak_margin_share_of_capital': item({ needs: 'capital' }),
      'margin.days_margin_above_capital': item({ unit: 'days', needs: 'capital' }),
    })
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(uncapitalised) }, null)
    const found = await group()
    expect(await tileOf(found, 'Share of the capital entered')).toContain('needs capital')
    expect(await tileOf(found, 'Gain on capital')).toContain('needs capital')
    expect(await tileOf(found, 'Days above the capital entered')).toContain('needs capital')
    expect(await tileOf(found, 'Peak margin used')).toContain('₹72,800.00')
  })

  it("names NSE Clearing's figure for a BSE index, and tones the gains by their sign", async () => {
    const bse = `${LABEL}; NSE Clearing's figure for a BSE index`
    const peak = { ...KNOWN.items['margin.peak_margin'], params: { label: bse, reading: 'reached on 2026-10-28 at 09:20:03' } }
    const named = report({ ...KNOWN.items, 'margin.peak_margin': peak })
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(named) })
    const found = await group()
    expect(await within(found).findByText(`Its figure: ${bse}.`)).toBeInTheDocument()
    const loss = within(found).getByRole('group', { name: 'Gain on peak margin' }).querySelector('strong')
    expect(loss).toHaveAttribute('data-tone', 'loss')
  })

  it('says a figure an older report lacks is not in it', async () => {
    const older = report({ ...KNOWN.items, 'margin.peak_margin_share_of_capital': undefined } as never)
    const { group } = opened({ [`GET ${MARGIN}`]: json(DONE), [`GET ${MARGIN}/report`]: json(older) })
    expect(await tileOf(await group(), 'Share of the capital entered')).toContain('not in this report')
  })

  it('offers to work the margin out again when it failed', async () => {
    const failed = { ...DONE, status: 'failed', summary: { error: 'the SPAN files are not configured' } }
    const { group } = opened({ [`GET ${MARGIN}`]: json(failed) }, CAPITAL, 'failed')
    const found = await group()
    expect(await within(found).findByText('the SPAN files are not configured')).toBeInTheDocument()
    expect(within(found).getByRole('button', { name: 'Work out the margin' })).toBeEnabled()
  })
})
