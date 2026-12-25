import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { figureLine, figureTitle, groupOfFigure, groupOfItem, itemLabel } from '../../src/results/analysisLabels'
import { columnTitle, tableTitle } from '../../src/results/tableLabels'
import { json } from '../pages/admin/serve'
import { drawn, resetCharts } from './plotting'
import { renderAt } from '../support/routed'
import { RUN, runRoutes } from './serveRun'
import { ANALYSIS, DONE, FIGURE, LISTED, REPORT, RUN_WITH, openAnalysis } from './statistics'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const ANALYSES = join(process.cwd(), '..', 'python', 'ssp_worker', 'analyses')
const WORKER = readFileSync(join(ANALYSES, 'margin.py'), 'utf8')
const KNOWN_DAYS = readFileSync(join(ANALYSES, 'margin_known.py'), 'utf8')
const LABEL = 'exchange margin, latest published parameters, no broker add-ons'
const CODE = /_/
const DROPPED_CALMAR = 'margin.calmar_on_peak_margin'

function named(pattern: RegExp, source = WORKER) {
  return [...source.matchAll(pattern)].map(([, name]) => `margin${name}`)
}

const ITEM = /f"\{NAME\}(\.[a-z_]+)"/g
const ITEMS = [...named(ITEM), ...named(ITEM, KNOWN_DAYS)]
const DRAWN = named(/f"\{NAME\}(_[a-z]+)"/g)
const LEFT_OUT = 'over 1 of 2 held days, leaving out 2026-10-28'
const WHOLE_NET = "the view's whole net P&L over the peak margin of 1 of 2 held days, leaving out 2026-10-28"

function item(patch: object) {
  return { value: null, n: 2, ci: null, method: 'a method', params: { label: LABEL }, seed: null, unit: 'ratio', ...patch }
}

const MARGIN = {
  ...REPORT,
  items: {
    'margin.days_unknown': item({ value: 1, unit: 'days', params: { reading: '1 with no SPAN file in force' } }),
    'margin.mean_daily_return_on_margin': item({ needs: "every held day's margin" }),
    'margin.not_named_here': item({ value: 1 }),
    'margin.peak_margin': item({
      value: 72_800,
      unit: '₹',
      params: { label: LABEL, reading: 'reached on 2026-10-28 at 09:20:03' },
    }),
    'margin.return_on_peak_margin': item({ value: 0.0123 }),
    'margin.peak_margin_known_days': item({ value: 70_000, n: 1, unit: '₹', params: { label: LABEL, reading: LEFT_OUT } }),
    'margin.return_on_peak_margin_known_days': item({ value: 0.0175, n: 1, params: { label: LABEL, reading: WHOLE_NET } }),
  },
}

async function opened(stored = MARGIN) {
  const { region } = await openAnalysis({
    [`GET ${RUN}`]: RUN_WITH([{ ...LISTED, kind: 'margin' }]),
    [`GET ${ANALYSIS}`]: json({ ...DONE, kind: 'margin', figures: ['margin_stack'], tables: ['margin_days', 'margin_files'] }),
    [`GET ${ANALYSIS}/report`]: json(stored),
    [`GET ${ANALYSIS}/figures/margin_stack`]: json(FIGURE),
  })
  const table = await within(region).findByRole('table', { name: 'Margin in numbers' })
  const cells = (label: string) => {
    const row = within(table).getByRole('cell', { name: label }).closest('tr') as HTMLElement
    return within(row)
      .getAllByRole('cell')
      .map((cell) => cell.textContent)
  }
  return { region, cells }
}

describe("the margin's report", () => {
  beforeEach(resetCharts)

  it('reads its money, its moment and its label in the Margin section', async () => {
    const { region, cells } = await opened()
    expect(within(region).getByText(/what the exchange would have blocked/i)).toBeInTheDocument()
    const [, value, basis, , method] = cells('Most margin blocked')
    expect([value, basis]).toEqual(['₹72,800.00', '2'])
    expect(method).toBe(`a method; reached on 2026-10-28 at 09:20:03; ${LABEL}`)
    expect(cells('Gain on the most margin blocked')[1]).toBe('1.23%')
  })

  it('lists the peak first and the counts of days last, whatever order the report holds them in', async () => {
    const { region } = await opened()
    const table = within(region).getByRole('table', { name: 'Margin in numbers' })
    const [, ...rows] = within(table).getAllByRole('row')
    expect(rows.map((row) => within(row).getAllByRole('cell')[0].textContent)).toEqual([
      'Most margin blocked',
      'Gain on the most margin blocked',
      'Average day’s gain on margin',
      'Most margin blocked, known days only',
      'Whole net profit on the known days’ most margin',
      'Days with margin unknown',
      'margin.not_named_here',
    ])
  })

  it('still reads the Calmar on the peak margin a stored report holds, by its name', async () => {
    const stored = { ...MARGIN, items: { ...MARGIN.items, [DROPPED_CALMAR]: item({ value: 3.25, unit: 'annualised' }) } }
    const { region, cells } = await opened(stored)
    expect(itemLabel(DROPPED_CALMAR)).toBe('Calmar ratio on the most margin blocked')
    expect(groupOfItem(DROPPED_CALMAR)).toBe('Margin')
    expect(cells('Calmar ratio on the most margin blocked')[1]).toBe('3.25 annualised')
    expect(within(region).queryByRole('cell', { name: DROPPED_CALMAR })).toBeNull()
    expect(ITEMS).not.toContain(DROPPED_CALMAR)
  })

  it('reads the peak over the known days with the count of days it covers', async () => {
    const { cells } = await opened()
    const [, value, basis, , method] = cells('Most margin blocked, known days only')
    expect([value, basis]).toEqual(['₹70,000.00', '1'])
    expect(method).toBe(`a method; ${LEFT_OUT}; ${LABEL}`)
    const [, gain, , , whole] = cells('Whole net profit on the known days’ most margin')
    expect([gain, whole]).toEqual(['1.75%', `a method; ${WHOLE_NET}; ${LABEL}`])
  })

  it('says what a figure needs, and why a day is unknown once', async () => {
    const { region, cells } = await opened()
    expect(cells('Average day’s gain on margin')[1]).toBe("needs every held day's margin")
    expect(cells('Days with margin unknown')[1]).toBe('1 day')
    expect(within(region).getAllByText(/no SPAN file in force/)).toHaveLength(1)
  })

  it('draws the stacked bar under its name and its line', async () => {
    const { region } = await opened()
    expect(await within(region).findByRole('heading', { name: 'Margin blocked, day by day' })).toBeInTheDocument()
    expect(within(region).getByText(/SPAN, exposure \(ELM\) and premium payable/)).toBeInTheDocument()
    expect(drawn.map(({ label }) => label)).toContain('Margin blocked, day by day')
  })

  it("opens the days, with the sum beside its parts, on the analysis's own page", async () => {
    const row = {
      date: '2026-10-26',
      elm: null,
      files: '',
      margin: null,
      net_pnl: -60_000,
      note: 'unknown: no SPAN file was in force for NIFTY',
      peak_ts: null,
      premium: 0,
      span: null,
    }
    renderAt('/analyses/an1', {
      ...runRoutes({}),
      [`GET ${ANALYSIS}`]: json({ ...DONE, kind: 'margin', figures: [], tables: ['margin_days', 'margin_files'] }),
      [`GET ${ANALYSIS}/report`]: json(MARGIN),
      [`GET ${ANALYSIS}/tables/margin_days`]: json({ name: 'margin_days', rows: [row] }),
    })
    expect(await screen.findByRole('heading', { name: 'Analysis: margin' })).toBeInTheDocument()
    const tables = await screen.findByRole('region', { name: 'Tables' })
    const names = within(tables).getAllByRole('button')
    expect(names.map((button) => button.textContent)).toEqual(['Margin blocked, each held day', 'The files read'])
    await userEvent.click(names[0])
    const table = await within(tables).findByRole('table', { name: 'Margin blocked, each held day' })
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual([
      ...['Date', 'SPAN', 'Exposure (ELM)', 'Premium', 'Margin', 'Peak time'],
      ...['Files', 'Net profit', 'Note'],
    ])
    expect(within(table).getAllByRole('cell').map((cell) => cell.textContent)).toEqual([
      ...['2026-10-26', 'unknown', 'unknown', '₹0.00', 'unknown', 'unknown'],
      ...['', '-₹600.00', 'unknown: no SPAN file was in force for NIFTY'],
    ])
  })

  it('has words for every number, figure and table the worker gives', () => {
    expect(ITEMS).toHaveLength(13)
    expect(DRAWN.toSorted()).toEqual(['margin_days', 'margin_files', 'margin_stack'])
    expect(ITEMS.filter((name) => itemLabel(name) === name || groupOfItem(name) !== 'Margin')).toEqual([])
    expect(figureTitle('margin_stack')).not.toMatch(CODE)
    expect(figureLine('margin_stack')).toMatch(/SPAN, exposure \(ELM\) and premium payable/)
    expect(groupOfFigure('margin_stack')).toBe('Margin')
    expect(['margin_days', 'margin_files'].map(tableTitle)).toEqual(['Margin blocked, each held day', 'The files read'])
  })

  it("reads every column of the worker's tables in words", () => {
    const columns = [...WORKER.matchAll(/\("([a-z0-9_]+)", pa\.[a-z0-9]+\(\)\)/g)].map(([, name]) => name)
    expect(columns).toEqual([
      ...['date', 'span', 'elm', 'premium', 'margin', 'peak_ts', 'net_pnl', 'files', 'note'],
      ...['file', 'sha256', 'days', 'note'],
    ])
    expect(columns.map(columnTitle)).toEqual([
      ...['Date', 'SPAN', 'Exposure (ELM)', 'Premium', 'Margin', 'Peak time', 'Net profit', 'Files', 'Note'],
      ...['File', 'SHA-256', 'Days', 'Note'],
    ])
  })
})
