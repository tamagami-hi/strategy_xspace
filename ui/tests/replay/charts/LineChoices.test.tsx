import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { LevelDef, ReplayLevels } from '../../../src/api/types/replay'
import { LineChoices } from '../../../src/replay/charts/LineChoices'
import { remembered } from '../../../src/replay/charts/layouts'
import { MINUTE_DATA } from '../../../src/replay/minuteData'
import { SPOT, drawn, pane, watchedWithTheStraddle } from '../chartPage'
import { at, state } from '../fixtures'
import { chartOf, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

const ENTRY_TITLE = 'entry line ago(spot, 15m)'
const ENTRY_CHOICE = `Entry, side 1: ${ENTRY_TITLE}`
const SPIKE_TITLE = 'line spike("atm_iv", 5m, 10, 5m).up'
const SPIKE_CHART = 'Entry, side 1: spike("atm_iv", 5m, 10, 5m).up >= 3'

function def(key: string, role: string, chart: LevelDef['chart'], label: string, clock: LevelDef['clock'] = 'second'): LevelDef {
  return { key, role, unit: 'paise', chart, label, condition: 'entry:0', part: 0, clock }
}

const ENTRY = def('entry:0:0:right', 'entry_line', { type: 'spot' }, 'ago(spot, 15m)')
const SPIKE = { ...def('entry:0:1:left', 'line', { type: 'condition', key: 'entry:0:1' }, 'spike("atm_iv", 5m, 10, 5m).up'), unit: 'number' as const, part: 1 }
const SPIKE_HOLDS = { ...def('entry:0:1:holds', 'holds', { type: 'condition', key: 'entry:0:1' }, 'spike("atm_iv", 5m, 10, 5m).up >= 3', 'step'), part: 1 }

const LEVELS: ReplayLevels = {
  from_start: true,
  defs: [ENTRY, SPIKE, SPIKE_HOLDS],
  from_ts: at(0),
  after: [10, 10],
  lines: { 'entry:0:0:right': [2_499_000, 2_499_500, 2_500_000], 'entry:0:1:left': [1, 2, 3] },
  steps: [{ ts: at(0), key: 'entry:0:0:live', value: 1 }],
  marks: [{ ts: at(10), kind: 'entry', side: 0 }],
}

async function shown() {
  const watching = await watchedWithTheStraddle()
  watching.send(['levels', LEVELS], ['state', state(30, { playing: false })])
  await drawn(SPOT)
  return watching
}

function circles(label: string) {
  return chartOf(label)
    .marks()
    .filter((mark) => mark.shape === 'circle')
}

async function openIndicators() {
  await userEvent.click(pane('1').getByRole('button', { name: /^Indicators/ }))
  return within(pane('1').getByRole('group', { name: 'Indicators shown' }))
}

describe("the strategy's lines in a chart's Indicators menu", () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('start off: no line, no axis label, no legend row and no circle of what fired', async () => {
    await shown()
    expect(chartOf(SPOT).line(ENTRY_TITLE)).toBeUndefined()
    expect(pane('1').queryByRole('list', { name: "The strategy's lines" })).toBeNull()
    expect(circles(SPOT)).toEqual([])
    expect(pane('1').getByRole('button', { name: 'Indicators' })).toHaveAttribute('aria-pressed', 'false')
    const menu = await openIndicators()
    const lines = within(menu.getByRole('group', { name: 'Strategy lines' }))
    const box = lines.getByRole('checkbox', { name: ENTRY_CHOICE })
    expect(box).not.toBeChecked()
    expect(box.closest('label')).toHaveAttribute('title', ENTRY_CHOICE)
  })

  it('draw a line ticked as before, count it on the button, keep it with the chart, and clear it when unticked', async () => {
    await shown()
    const menu = await openIndicators()
    await userEvent.click(menu.getByRole('checkbox', { name: ENTRY_CHOICE }))
    await waitFor(() => expect(chartOf(SPOT).line(ENTRY_TITLE)?.data().length).toBeGreaterThan(0))
    expect(pane('1').getByRole('list', { name: "The strategy's lines" })).toHaveTextContent(`${ENTRY_TITLE} 25,000.00, in force`)
    expect(circles(SPOT)).toHaveLength(1)
    expect(pane('1').getByRole('button', { name: 'Indicators 1' })).toHaveAttribute('aria-pressed', 'true')
    expect(remembered().looks[0].strategyLines).toHaveLength(1)
    await userEvent.click(menu.getByRole('checkbox', { name: ENTRY_CHOICE }))
    await waitFor(() => expect(chartOf(SPOT).line(ENTRY_TITLE)).toBeUndefined())
    expect(pane('1').queryByRole('list', { name: "The strategy's lines" })).toBeNull()
    expect(circles(SPOT)).toEqual([])
    expect(remembered().looks[0].strategyLines).toEqual([])
  })

  it("leave a condition's own chart drawing its lines, with no checkbox for them", async () => {
    await shown()
    await userEvent.selectOptions(pane('1').getByRole('combobox', { name: 'Chart of' }), screen.getByRole('option', { name: SPIKE_CHART }))
    await waitFor(() => expect(chartOf(SPIKE_CHART).line(SPIKE_TITLE)?.data().length).toBeGreaterThan(0))
    expect(pane('1').getByRole('list', { name: "The strategy's lines" })).toHaveTextContent(SPIKE_TITLE)
    const menu = await openIndicators()
    expect(menu.queryByRole('group', { name: 'Strategy lines' })).toBeNull()
    expect(pane('1').getByRole('button', { name: 'Indicators' })).toBeInTheDocument()
  })
})

describe('one ladder read by two sides of one strategy', () => {
  const LADDER = '1.02 * first_known(ema(spot, 180), ema(spot, 120), ema(spot, 60))'
  const owner = (key: string, role: string, condition: string): LevelDef => ({ ...def(key, role, { type: 'spot' }, LADDER), condition })
  const rungsOf = (line: LevelDef): LevelDef[] =>
    ['3 min', '2 min', '1 min'].map((label, at) => ({ ...line, key: `${line.key}:rung:${at}`, role: 'rung', label, clock: 'changes' }))
  const CALL = owner('entry:1:0:right', 'entry_line', 'entry:1')
  const PUT = owner('side_exit:0:0:0:right', 'trailing_line', 'side_exit:0:0')
  const DEFS = [CALL, ...rungsOf(CALL), PUT, ...rungsOf(PUT)]
  const PAIR: ReplayLevels = {
    ...LEVELS,
    defs: DEFS,
    lines: Object.fromEntries(DEFS.map((each) => [each.key, [2_499_000, 2_499_500, 2_500_000]])),
    steps: [],
    marks: [],
  }

  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('lists its rungs once, names each line by its side, and draws the rungs when ticked', async () => {
    const watching = await watchedWithTheStraddle()
    watching.send(['levels', PAIR], ['state', state(30, { playing: false })])
    await drawn(SPOT)
    const menu = await openIndicators()
    const lines = within(menu.getByRole('group', { name: 'Strategy lines' }))
    expect(lines.getAllByRole('checkbox').map((box) => box.closest('label')?.textContent)).toEqual([
      'Side 2 entry: entry line 1.02 * first_known(…)',
      'Fibonacci rungs (1 to 3 min)',
      'Side 1 exit: trailing line 1.02 * first_known(…)',
    ])
    expect(chartOf(SPOT).line('3 min')).toBeUndefined()
    await userEvent.click(lines.getByRole('checkbox', { name: 'Fibonacci rungs (1 to 3 min)' }))
    await waitFor(() => expect(chartOf(SPOT).line('3 min')?.data().length).toBeGreaterThan(0))
    expect(chartOf(SPOT).line(`trailing line ${LADDER}`)).toBeUndefined()
    expect(pane('1').getByRole('button', { name: 'Indicators 1' })).toHaveAttribute('aria-pressed', 'true')
  })
})

describe('the strategy lines of a candle day', () => {
  const CHOICE = { id: 'a', label: 'Entry: spot', title: 'Entry: spot', keys: ['entry:0'], slot: 0, formerIds: [] }

  it('say under their heading that the strategy follows minute data', () => {
    render(<LineChoices choices={[CHOICE]} on={[]} onChange={() => {}} minutes={MINUTE_DATA('5m')} />)
    const group = within(screen.getByRole('group', { name: 'Strategy lines' }))
    expect(group.getByText(MINUTE_DATA('5m'))).toBeInTheDocument()
  })

  it('say nothing of minutes on a day of seconds', () => {
    render(<LineChoices choices={[CHOICE]} on={[]} onChange={() => {}} />)
    expect(screen.queryByText(/Minute data/)).not.toBeInTheDocument()
  })
})
