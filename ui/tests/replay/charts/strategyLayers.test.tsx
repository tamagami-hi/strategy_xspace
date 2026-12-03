import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { LevelDef } from '../../../src/api/types/replay'
import { EMPTY_BOOK, addLevels } from '../../../src/replay/levelBook'
import { freeLevelsOf } from '../../../src/replay/charts/freeLevels'
import { conditionCharts, isOnChart, mtmSeries, paneLevelsOf } from '../../../src/replay/charts/paneLevels'
import { StrategyLayers } from '../../../src/replay/charts/StrategyLayers'
import { CE, at, instrumentsOf } from '../fixtures'

function def(key: string, role: string, chart: LevelDef['chart']): LevelDef {
  return { key, role, unit: 'paise', chart, label: key, condition: null, part: null, clock: 'step' }
}

const DEFS = [
  def('leg:0:stop', 'stop', { type: 'leg', leg: 0 }),
  def('leg:0:reentry', 'reentry', { type: 'leg', leg: 0 }),
  def('book:max_loss', 'max_loss', { type: 'strategy_mtm' }),
  def('range:high', 'range_high', { type: 'spot' }),
]

const BOOK = addLevels(EMPTY_BOOK, {
  from_start: true,
  defs: DEFS,
  from_ts: at(1),
  after: [1, 1],
  lines: { 'book:mtm': [null, -97_500, 591_500] },
  steps: [
    { ts: at(2), key: 'leg:0:reentry', value: 10_140 },
    { ts: at(3), key: 'book:max_loss', value: -18_000_000 },
  ],
  marks: [],
})

describe('the free levels', () => {
  it('step at their changes and reach the replay second, in rupees', () => {
    const levels = freeLevelsOf(BOOK, [DEFS[1]], at(9), (ts) => ts)
    expect(levels).toEqual([
      {
        key: 'leg:0:reentry',
        title: 'leg:0:reentry',
        points: [
          { ts: at(2), value: 101.4 },
          { ts: at(9), value: 101.4 },
        ],
      },
    ])
    expect(freeLevelsOf(BOOK, [DEFS[1]], at(1), (ts) => ts)).toEqual([])
  })

  it('go to the chart whose units they share: the leg, Strategy MTM or the spot', () => {
    const fills = [{ ts: at(1), leg: 0, security_id: CE.security_id, side: 'sell' as const, qty: 65, price_paise: 10_140, reason: 'entry' }]
    const instruments = instrumentsOf(CE)
    const onCall = paneLevelsOf({ kind: 'ce', strike: CE.strike_paise ?? 0 }, fills, BOOK, at(9), instruments, [])
    expect(onCall.free.map((each) => each.key)).toEqual(['leg:0:reentry'])
    expect(onCall.boxes).toHaveLength(1)
    const onMtm = paneLevelsOf({ kind: 'strategy_mtm' }, fills, BOOK, at(9), instruments, [])
    expect(onMtm.free.map((each) => each.key)).toEqual(['book:max_loss'])
    const onStraddle = paneLevelsOf({ kind: 'atm_straddle' }, fills, BOOK, at(9), instruments, [])
    expect(onStraddle.boxes).toEqual([])
    expect(onStraddle.free).toEqual([])
    expect(isOnChart({ type: 'spot' }, { kind: 'spot' }, new Set(), [])).toBe(true)
    expect(isOnChart({ type: 'atm_straddle' }, { kind: 'spot' }, new Set(), [])).toBe(false)
  })

  it('draw Strategy MTM from the record in rupees, unknown as a gap', () => {
    expect(mtmSeries(BOOK)).toEqual({ ts: [at(1), at(2), at(3)], value: [null, -975, 5_915], strike: null })
  })
})

describe("a condition's own chart", () => {
  const read = (key: string, condition: string, role: string, label: string): LevelDef => ({
    key: `${key}:${role === 'holds' ? 'holds' : 'left'}`,
    role,
    unit: role === 'holds' ? 'bool' : 'number',
    chart: { type: 'condition', key },
    label,
    condition,
    part: 0,
    clock: role === 'holds' ? 'step' : 'second',
  })
  const charted = (key: string, condition: string, text: string) => [read(key, condition, 'line', 'rsi(spot, 14)'), read(key, condition, 'holds', text)]

  it("is named by its condition, a side's own exit and then every side's entry by its side", () => {
    const defs = [
      ...charted('entry:1:0', 'entry:1', 'rsi(spot, 14) > 70'),
      ...charted('side_exit:0:1:0', 'side_exit:0:1', 'rsi(spot, 14) < 30'),
      ...charted('exit:0:0', 'exit:0', 'rsi(spot, 14) < 20'),
    ]
    const book = addLevels(EMPTY_BOOK, { from_start: true, defs, from_ts: at(1), after: [1, 1], lines: {}, steps: [], marks: [] })
    expect(conditionCharts(book).map(({ label }) => label)).toEqual([
      'Side 2 entry: rsi(spot, 14) > 70',
      'Side 1 exit: rsi(spot, 14) < 30',
      'Exit 1: rsi(spot, 14) < 20',
    ])
    const shared = addLevels(EMPTY_BOOK, { from_start: true, defs: defs.slice(0, 2), from_ts: at(1), after: [1, 1], lines: {}, steps: [], marks: [] })
    expect(conditionCharts(shared).map(({ label }) => label)).toEqual(['Entry, side 2: rsi(spot, 14) > 70'])
  })
})

describe('the Strategy menu', () => {
  it('turns boxes and levels on and off, each kept with the chart, and leaves the lines to the Indicators menu', async () => {
    const onLayers = vi.fn()
    render(<StrategyLayers layers={{ boxes: true, levels: true }} onLayers={onLayers} />)
    await userEvent.click(screen.getByRole('button', { name: 'Strategy' }))
    const menu = screen.getByRole('group', { name: 'The strategy drawn' })
    expect(within(menu).getAllByRole('checkbox').map((box) => box.closest('label')?.textContent)).toEqual(['Boxes', 'Levels'])
    await userEvent.click(screen.getByRole('checkbox', { name: 'Boxes' }))
    expect(onLayers).toHaveBeenLastCalledWith({ boxes: false, levels: true })
    await userEvent.click(screen.getByRole('checkbox', { name: 'Levels' }))
    expect(onLayers).toHaveBeenLastCalledWith({ boxes: true, levels: false })
  })

  it('names the menu it opens, closes on Escape with focus back on its button, and closes when focus leaves it', async () => {
    render(
      <>
        <StrategyLayers onLayers={vi.fn()} />
        <button type="button">elsewhere</button>
      </>,
    )
    const button = screen.getByRole('button', { name: 'Strategy' })
    expect(button).not.toHaveAttribute('aria-pressed')
    await userEvent.click(button)
    expect(button).toHaveAttribute('aria-controls', screen.getByRole('group', { name: 'The strategy drawn' }).id)
    await userEvent.click(screen.getByRole('checkbox', { name: 'Boxes' }))
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('group', { name: 'The strategy drawn' })).toBeNull()
    expect(button).toHaveFocus()
    await userEvent.click(button)
    screen.getByRole('button', { name: 'elsewhere' }).focus()
    await screen.findByRole('button', { name: 'Strategy' })
    expect(screen.queryByRole('group', { name: 'The strategy drawn' })).toBeNull()
  })
})
