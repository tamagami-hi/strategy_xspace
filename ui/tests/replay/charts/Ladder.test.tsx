import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { LevelDef, ReplayLevels } from '../../../src/api/types/replay'
import { json } from '../../pages/admin/serve'
import { SPOT, drawn, layout, pane, watched, watchedWithTheStraddle } from '../chartPage'
import { at, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'
import { dayOf, seriesPath } from '../page'
import { simRoutes, simState, simulate } from '../../simulator/page'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const LADDER = 'Fibonacci ladder'
const EMA_8 = 'Ladder EMA 8'
const LADDER_TITLES = [8, 13, 21, 34, 55, 89].map((length) => `Ladder EMA ${length}`)
const SECONDS = 3_000
const PRICES = Array.from({ length: SECONDS + 1 }, (_, second) => 2_500_000 + Math.round(Math.sin(second / 200) * 30_000) + 3 * second)
const ALPHA = 2 / 9

async function open(name = '1') {
  await userEvent.click(pane(name).getByRole('button', { name: /^Indicators/ }))
  return within(pane(name).getByRole('group', { name: 'Indicators shown' }))
}

function closesOfBars(width: number) {
  return Array.from({ length: SECONDS / width }, (_, bar) => PRICES[width * (bar + 1)] / 100)
}

function eightBarsByHand(closes: readonly number[]) {
  const values: (number | null)[] = closes.map(() => null)
  let held = closes.slice(0, 8).reduce((sum, close) => sum + close, 0) / 8
  values[7] = held
  for (let bar = 8; bar < closes.length; bar += 1) {
    held = ALPHA * closes[bar] + (1 - ALPHA) * held
    values[bar] = held
  }
  return values
}

function valuesOf(title: string, label = SPOT) {
  return (chartOf(label).line(title)?.data() ?? []).map((datum) => datum.value)
}

function expectWorked(found: readonly (number | undefined)[], worked: readonly (number | null)[]) {
  expect(found).toHaveLength(worked.length)
  worked.forEach((value, bar) => (value === null ? expect(found[bar], `bar ${bar}`).toBeUndefined() : expect(found[bar], `bar ${bar}`).toBeCloseTo(value, 9)))
}

describe('the Fibonacci ladder on a price chart (UI-15)', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('redraws from five-minute bars when the chart moves from 1m to 5m, the 8-bar EMA as worked by hand', async () => {
    const watching = await watched({ [`GET ${seriesPath('spot')}`]: json(dayOf(PRICES)) })
    watching.send(['state', state(SECONDS)])
    await drawn(SPOT)
    const menu = await open()
    await userEvent.click(menu.getByRole('checkbox', { name: LADDER }))
    await waitFor(() => expect(valuesOf(EMA_8)).toHaveLength(SECONDS / 60))
    expectWorked(valuesOf(EMA_8), eightBarsByHand(closesOfBars(60)))
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { name: '5m' }))
    await waitFor(() => expect(valuesOf(EMA_8)).toHaveLength(SECONDS / 300))
    const worked = eightBarsByHand(closesOfBars(300))
    expectWorked(valuesOf(EMA_8), worked)
    expectWorked(valuesOf(LADDER), worked)
    expect(valuesOf('Ladder EMA 13').every((value) => value === undefined)).toBe(true)
  })

  it('is off until turned on, in every chart of the replay, its factor field showing ×1.00 in use (UI-18)', async () => {
    const watching = await watched()
    watching.send(['state', state(300)])
    await drawn(SPOT)
    await layout('Four charts')
    for (const name of ['1', '2', '3', '4']) {
      await waitFor(() => expect(pane(name).getByRole('button', { name: /^Indicators/ })).toBeInTheDocument())
      const menu = await open(name)
      expect(menu.getByRole('checkbox', { name: LADDER })).not.toBeChecked()
      expect(menu.getByRole('spinbutton', { name: 'Ladder line ×' })).toHaveValue(1)
      expect(menu.queryByText(/drawn at ×1\.00/)).not.toBeInTheDocument()
      await userEvent.click(pane(name).getByRole('button', { name: /^Indicators/ }))
    }
    for (const title of [...LADDER_TITLES, LADDER]) {
      expect(chartOf(SPOT).line(title)).toBeUndefined()
    }
  })

  it('draws the ladder line at the factor entered on the chart, keeps it with the chart, and labels no value on the price axis (UI-18, Q130)', async () => {
    const watching = await watched({ [`GET ${seriesPath('spot')}`]: json(dayOf(PRICES)) })
    watching.send(['state', state(SECONDS)])
    await drawn(SPOT)
    const menu = await open()
    await userEvent.click(menu.getByRole('checkbox', { name: LADDER }))
    await waitFor(() => expect(valuesOf(EMA_8)).toHaveLength(SECONDS / 60))
    const worked = eightBarsByHand(closesOfBars(60)).slice(0, 12)
    expectWorked(valuesOf(LADDER).slice(0, 12), worked)
    const field = menu.getByRole('spinbutton', { name: 'Ladder line ×' })
    await userEvent.clear(field)
    await userEvent.type(field, '1.02')
    await waitFor(() => expectWorked(valuesOf(LADDER).slice(0, 12), worked.map((value) => (value === null ? null : value * 1.02))))
    expectWorked(valuesOf(EMA_8), eightBarsByHand(closesOfBars(60)))
    expect(chartOf(SPOT).line(LADDER)?.options.lastValueVisible).toBe(false)
    const kept = JSON.parse(localStorage.getItem('strategyspace.replay.charts') ?? '{}') as { looks: { ladderFactor?: number }[] }
    expect(kept.looks[0].ladderFactor).toBe(1.02)
    expect(field).toHaveValue(1.02)
  })

  it("is offered on the simulator's chart through the same menu, off until turned on", async () => {
    const { send } = await simulate(simRoutes())
    send(['state', simState(300)])
    await userEvent.click(await screen.findByRole('tab', { name: 'Charts' }))
    await drawn(SPOT)
    const menu = await open()
    const box = menu.getByRole('checkbox', { name: LADDER })
    expect(box).not.toBeChecked()
    expect(chartOf(SPOT).line(LADDER)).toBeUndefined()
    await userEvent.click(box)
    await waitFor(() => expect(chartOf(SPOT).line(LADDER)?.data().length).toBeGreaterThan(0))
  })
})

describe("a strategy's own Fibonacci rungs beside the indicator", () => {
  const TEXT = '1.02 * first_known(ema(spot, 180), ema(spot, 120), ema(spot, 60))'
  const RUNGS = ['3 min', '2 min', '1 min']
  const OWNER: LevelDef = { key: 'side_exit:0:0:0:right', role: 'trailing_line', unit: 'paise', chart: { type: 'spot' }, label: TEXT, condition: 'side_exit:0:0', part: 0, clock: 'second' }
  const DEFS = [OWNER, ...RUNGS.map((label, rung): LevelDef => ({ ...OWNER, key: `${OWNER.key}:rung:${rung}`, role: 'rung', label, clock: 'changes' }))]
  const LEVELS: ReplayLevels = {
    from_start: true,
    defs: DEFS,
    from_ts: at(0),
    after: [10, 10],
    lines: Object.fromEntries(DEFS.map((each, row) => [each.key, [2_499_000 + row, 2_499_500 + row, 2_500_000 + row]])),
    steps: [],
    marks: [],
  }

  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('stays as it was, its name, checkbox and drawn values, when the ladder is turned on', async () => {
    const watching = await watchedWithTheStraddle()
    watching.send(['levels', LEVELS], ['state', state(30, { playing: false })])
    await drawn(SPOT)
    const menu = await open()
    const strategyLines = () => within(menu.getByRole('group', { name: 'Strategy lines' }))
    const labels = () => strategyLines().getAllByRole('checkbox').map((box) => box.closest('label')?.textContent)
    const before = labels()
    expect(before).toContain('Fibonacci rungs (1 to 3 min)')
    await userEvent.click(strategyLines().getByRole('checkbox', { name: 'Fibonacci rungs (1 to 3 min)' }))
    await waitFor(() => expect(chartOf(SPOT).line('3 min')?.data().length).toBeGreaterThan(0))
    const drawnRungs = RUNGS.map((title) => chartOf(SPOT).line(title)?.data())
    await userEvent.click(menu.getByRole('checkbox', { name: LADDER }))
    await waitFor(() => expect(chartOf(SPOT).line(LADDER)).toBeDefined())
    expect(labels()).toEqual(before)
    expect(strategyLines().getByRole('checkbox', { name: 'Fibonacci rungs (1 to 3 min)' })).toBeChecked()
    expect(RUNGS.map((title) => chartOf(SPOT).line(title)?.data())).toEqual(drawnRungs)
    expect(pane('1').getByRole('button', { name: 'Indicators 2' })).toBeInTheDocument()
  })
})
