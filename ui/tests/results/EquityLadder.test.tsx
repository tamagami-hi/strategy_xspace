import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartColour, chooseTheme, themeSheet } from '../charts/themeSheet'
import { json } from '../pages/admin/serve'
import { chartOf, resetCharts } from '../replay/lightweightCharts'
import { renderAt } from '../support/routed'
import { RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const LADDER = 'Fibonacci ladder'
const LENGTHS = [8, 13, 21, 34, 55, 89]
const EMAS = LENGTHS.map((length) => `Ladder EMA ${length}`)
const TITLES = [...EMAS, LADDER]
const POINTS = 120
const GAP = 100
const MINUTE = 60_000
const START = Date.parse('2026-10-19T09:15:00+05:30')

const VALUES = Array.from({ length: POINTS }, (_, at) => (at === GAP ? null : Math.round(Math.sin(at / 7) * 250_000) + at * 1_500))
const CURVE = VALUES.map((value, at) => ({ ts: START + at * MINUTE, date: '2026-10-19', equity_paise: value }))

function emaByHand(values: readonly (number | null)[], length: number) {
  const alpha = 2 / (length + 1)
  let seed: number[] = []
  let held: number | null = null
  return values.map((value) => {
    if (value === null) {
      seed = []
      held = null
    } else if (held === null) {
      seed = [...seed, value]
      held = seed.length === length ? seed.reduce((sum, each) => sum + each, 0) / length : null
    } else {
      held = alpha * value + (1 - alpha) * held
    }
    return held
  })
}

const WORKED = LENGTHS.map((length) => emaByHand(VALUES, length))
const LADDER_BY_HAND = VALUES.map((_, at) => WORKED.map((ema) => ema[at]).findLast((value) => value !== null) ?? null)

function openRun() {
  renderAt('/runs/r1', runRoutes({ [`GET ${RUN}/equity?adjustment=base`]: json({ view: 'base', resolution: 'downsampled', points: CURVE }) }))
}

async function equityDrawn() {
  await waitFor(() => expect(chartOf('Equity').data()).toHaveLength(POINTS))
  return within(await screen.findByRole('region', { name: 'Profit so far, day by day' }))
}

async function openMenu() {
  const card = await equityDrawn()
  await userEvent.click(card.getByRole('button', { name: /^Indicators/ }))
  return within(card.getByRole('group', { name: 'Indicators shown' }))
}

async function ladderTicked() {
  const menu = await openMenu()
  await userEvent.click(menu.getByRole('checkbox', { name: LADDER }))
  await waitFor(() => expect(chartOf('Equity').line(LADDER)?.data()).toHaveLength(POINTS))
  return menu
}

function drawnValues(title: string) {
  return (chartOf('Equity').line(title)?.data() ?? []).map((datum) => datum.value)
}

function expectWorked(found: readonly (number | undefined)[], worked: readonly (number | null)[]) {
  expect(found).toHaveLength(worked.length)
  worked.forEach((value, at) => (value === null ? expect(found[at], `point ${at}`).toBeUndefined() : expect(found[at], `point ${at}`).toBeCloseTo(value, 6)))
}

describe("the Fibonacci ladder on the results' equity chart (UI-22)", () => {
  beforeEach(() => {
    resetCharts()
  })

  it('is offered alone in the Equity card\'s Indicators menu, off until ticked, with no factor field', async () => {
    openRun()
    const menu = await openMenu()
    expect(menu.getAllByRole('checkbox').map((box) => box.closest('label')?.textContent)).toEqual([LADDER])
    expect(menu.getByRole('checkbox', { name: LADDER })).not.toBeChecked()
    expect(menu.queryByRole('spinbutton')).not.toBeInTheDocument()
    expect(menu.getByRole('checkbox', { name: LADDER }).closest('label')).toHaveAttribute(
      'title',
      'Fibonacci ladder: EMAs of 8, 13, 21, 34, 55 and 89 points of this curve, and a line on the longest one known.',
    )
    TITLES.forEach((title) => expect(chartOf('Equity').line(title)).toBeUndefined())
  })

  it("works its EMAs on the curve's own points, the line on the longest known, unknown before the 8-point EMA is known and again after a gap", async () => {
    openRun()
    await ladderTicked()
    const times = chartOf('Equity').data().map((datum) => datum.time)
    TITLES.forEach((title) => expect(chartOf('Equity').line(title)?.data().map((datum) => datum.time)).toEqual(times))
    EMAS.forEach((title, rung) => expectWorked(drawnValues(title), WORKED[rung]))
    const ladder = drawnValues(LADDER)
    expectWorked(ladder, LADDER_BY_HAND)
    expect(ladder.slice(0, 7).every((value) => value === undefined)).toBe(true)
    expect(ladder[7]).toBeCloseTo((VALUES.slice(0, 8) as number[]).reduce((sum, value) => sum + value, 0) / 8, 6)
    expect(ladder[GAP - 1]).toBeCloseTo(WORKED[5][GAP - 1] ?? Number.NaN, 6)
    expect(ladder.slice(GAP, GAP + 8).every((value) => value === undefined)).toBe(true)
    expect(ladder[GAP + 8]).toBeCloseTo(WORKED[0][GAP + 8] ?? Number.NaN, 6)
    expect(ladder[GAP + 13]).toBeCloseTo(WORKED[1][GAP + 13] ?? Number.NaN, 6)
  })

  it("keeps the ladder ticked with the run's page, and takes it off when unticked", async () => {
    openRun()
    await ladderTicked()
    await userEvent.click(screen.getByRole('tab', { name: 'Risk and confidence' }))
    await userEvent.click(screen.getByRole('tab', { name: 'Summary' }))
    const card = await equityDrawn()
    expect(card.getByRole('button', { name: 'Indicators 1' })).toBeInTheDocument()
    await waitFor(() => expect(chartOf('Equity').line(LADDER)?.data()).toHaveLength(POINTS))
    await userEvent.click(card.getByRole('button', { name: 'Indicators 1' }))
    await userEvent.click(within(card.getByRole('group', { name: 'Indicators shown' })).getByRole('checkbox', { name: LADDER }))
    await waitFor(() => TITLES.forEach((title) => expect(chartOf('Equity').line(title)).toBeUndefined()))
  })
})

describe("the equity chart's ladder in both themes", () => {
  let removeSheet: () => void

  beforeEach(() => {
    resetCharts()
    removeSheet = themeSheet()
    chooseTheme('light')
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  it("draws as the replay's ladder: the EMAs dotted and graded in the sequential scale, the line solid, wider and in its own colour, with no price label", async () => {
    openRun()
    await ladderTicked()
    const option = (title: string, name: string) => chartOf('Equity').line(title)?.options[name]
    const graded = (theme: 'light' | 'dark') => [
      ...LENGTHS.map((_, rung) => chartColour(`--chart-sequential-${rung + 2}`, theme)),
      chartColour('--chart-series-7', theme),
    ]
    expect(TITLES.map((title) => option(title, 'lineStyle'))).toEqual([1, 1, 1, 1, 1, 1, 0])
    expect(TITLES.map((title) => option(title, 'lineWidth'))).toEqual([1, 1, 1, 1, 1, 1, 2])
    expect(TITLES.map((title) => option(title, 'lastValueVisible'))).toEqual(TITLES.map(() => false))
    expect(TITLES.map((title) => option(title, 'color'))).toEqual(graded('light'))
    act(() => chooseTheme('dark'))
    await waitFor(() => TITLES.forEach((title, at) => expect(chartOf('Equity').line(title)?.applyOptions).toHaveBeenLastCalledWith({ color: graded('dark')[at] })))
  })
})
