import { describe, expect, it } from 'vitest'
import type { LevelDef, ReplayFill, ReplayLevels } from '../../../src/api/types/replay'
import { EMPTY_BOOK, addLevels } from '../../../src/replay/levelBook'
import { bookBoxes, boxLines, distances, legBoxes, readingText, riskReward } from '../../../src/replay/charts/boxes'

const DAY = Date.UTC(2026, 9, 26) - 19_800_000
const at = (clock: string) => {
  const [hours, minutes, seconds] = clock.split(':').map(Number)
  return DAY + ((hours * 60 + minutes) * 60 + seconds) * 1000
}

function fill(clock: string, side: 'buy' | 'sell', price: number, reason: string, decided?: string): ReplayFill {
  const made: ReplayFill = { ts: at(clock), leg: 0, key: 'OPT:NFO:NIFTY:2026-11-03:2500000:CE', side, qty: 65, price_paise: price, reason }
  return decided === undefined ? made : { ...made, decision_ts: at(decided) }
}

function step(clock: string, key: string, value: number | null) {
  return { ts: at(clock), key, value }
}

function bookOf(steps: ReplayLevels['steps']) {
  return addLevels(EMPTY_BOOK, { from_start: true, defs: [], from_ts: null, after: [], lines: {}, steps, marks: [] })
}

const TRAILED = bookOf([
  step('09:20:01', 'leg:0:stop', 13_140),
  step('09:20:01', 'leg:0:target', 8_140),
  step('09:24:12', 'leg:0:stop', 12_640),
  step('11:42:17', 'leg:0:stop', null),
  step('11:42:17', 'leg:0:target', null),
])
const FILLS = [fill('09:20:01', 'sell', 10_140, 'entry'), fill('11:42:17', 'buy', 12_690, 'trail', '11:42:16')]

describe('the position box at a trail', () => {
  it('is a short box whose stop steps from 131.40 to 126.40 and whose target stays at 81.40', () => {
    const [box] = legBoxes(FILLS, TRAILED, at('15:00:00'))
    expect(box.short).toBe(true)
    expect(box.entry).toBe(101.4)
    expect(box.stops).toEqual([
      { from: at('09:20:01'), to: at('09:24:12'), price: 131.4 },
      { from: at('09:24:12'), to: at('11:42:17'), price: 126.4 },
    ])
    expect(box.targets).toEqual([{ from: at('09:20:01'), to: at('11:42:17'), price: 81.4 }])
    expect(box.steps).toBe(1)
    expect(box.initialStop).toBe(131.4)
  })

  it('reads R:R 0.67 at entry and 0.80 once trailed, and its distances at 09:24:14', () => {
    const [box] = legBoxes(FILLS.slice(0, 1), TRAILED, at('09:24:14'))
    expect(box.open).toBe(true)
    const read = riskReward(box, at('09:24:14'))
    expect(read.atEntry).toEqual({ kind: 'ratio', ratio: 0.67, risk: 30, reward: 20 })
    expect(read.now).toMatchObject({ kind: 'ratio', ratio: 0.8 })
    expect(readingText(read.now)).toBe('R:R 0.80')
    const away = distances(box, at('09:24:14'), 91.4)
    expect(away.toTarget).toBeCloseTo(10, 6)
    expect(away.toStop).toBeCloseTo(35, 6)
  })

  it('lists its levels when pointed at, in rupees a unit and for the quantity, and how the stop came to be there', () => {
    const [box] = legBoxes(FILLS.slice(0, 1), TRAILED, at('09:24:14'))
    expect(boxLines(box, at('09:24:14'), 91.4)).toEqual([
      'Leg 1, sold 65',
      'entry ₹101.40',
      'stop ₹126.40 a unit, ₹8,216.00 for 65, trailed 1 step from ₹131.40',
      'target ₹81.40 a unit, ₹5,291.00 for 65',
      'R:R 0.67 at entry, R:R 0.80 now',
      '₹10.00 to the target, ₹35.00 to the stop',
    ])
  })

  it('closes at 11:42:17 with trail and its decision at 11:42:16', () => {
    const [box] = legBoxes(FILLS, TRAILED, at('15:00:00'))
    expect(box.open).toBe(false)
    expect(box.to).toBe(at('11:42:17'))
    expect(box.exit).toEqual({ ts: at('11:42:17'), decision: at('11:42:16'), reason: 'trail' })
  })

  it('says no risk left once a lock takes the stop past the entry, and no target or no stop in words', () => {
    const locked = bookOf([step('09:24:12', 'leg:0:stop', 9_520)])
    const [box] = legBoxes(FILLS.slice(0, 1), locked, at('09:30:00'))
    expect(readingText(riskReward(box, at('09:30:00')).now)).toBe('no risk left: the stop keeps ₹6.20 a unit')
    expect(readingText(riskReward(box, at('09:20:01')).atEntry)).toBe('no stop')
    const stopped = bookOf([step('09:20:01', 'leg:0:stop', 13_140)])
    const [plain] = legBoxes(FILLS.slice(0, 1), stopped, at('09:30:00'))
    expect(readingText(riskReward(plain, at('09:30:00')).now)).toBe('no target')
  })

  it('opens a box for every position a leg opens, a bought one long', () => {
    const fills = [
      fill('09:20:01', 'buy', 10_160, 'entry'),
      fill('11:42:17', 'sell', 12_660, 'target'),
      fill('13:05:45', 'buy', 10_150, 're_entry'),
    ]
    const boxes = legBoxes(fills, EMPTY_BOOK, at('14:00:00'))
    expect(boxes.map((box) => [box.short, box.open, box.from])).toEqual([
      [false, false, at('09:20:01')],
      [false, true, at('13:05:45')],
    ])
    expect(boxes[1].to).toBe(at('14:00:00'))
    expect(boxes[0].stops).toEqual([])
  })
})

describe("the book's box on Strategy MTM", () => {
  it('is a long box from the base, its stop trailing below, closed where the base leaves', () => {
    const book = bookOf([
      step('09:20:01', 'book:base', 0),
      step('09:20:01', 'book:stop', -150_000),
      step('09:24:12', 'book:stop', -148_000),
      step('12:30:00', 'book:stop', -142_000),
      step('13:59:59', 'book:base', null),
      step('13:59:59', 'book:stop', null),
    ])
    const exits = [fill('09:20:01', 'sell', 10_140, 'entry'), fill('14:00:00', 'buy', 10_510, 'overall_sl')]
    const [box] = bookBoxes(exits, book, at('15:00:00'))
    expect(box.short).toBe(false)
    expect(box.entry).toBe(0)
    expect(box.stops.map((edge) => edge.price)).toEqual([-1_500, -1_480, -1_420])
    expect(box.to).toBe(at('13:59:59'))
    expect(box.exit?.reason).toBe('overall_sl')
    expect(readingText(riskReward(box, at('13:00:00')).now)).toBe('no target')
  })

  it('ends a box where the base moves with no gap, as while the other side is still closing, so no two overlap', () => {
    const book = bookOf([
      step('09:33:20', 'book:base', -89_050),
      step('09:33:21', 'book:base', -89_300),
      step('09:33:22', 'book:base', -89_700),
      step('09:38:07', 'book:base', null),
    ])
    const fills = [fill('09:33:20', 'sell', 10_140, 'entry'), fill('09:38:08', 'buy', 12_690, 'overall_sl')]
    const boxes = bookBoxes(fills, book, at('09:40:00'))
    expect(boxes.map(({ from, to, entry, exit }) => [from, to, entry, exit?.reason])).toEqual([
      [at('09:33:20'), at('09:33:21'), -890.5, undefined],
      [at('09:33:21'), at('09:33:22'), -893, undefined],
      [at('09:33:22'), at('09:38:07'), -897, 'overall_sl'],
    ])
  })

  it("closes a side's box with the fill that closed its own leg, whatever the other side fills in that second or after", () => {
    const book = bookOf([
      step('09:20:01', 'book:base', 0),
      step('10:00:00', 'book:base', null),
      step('10:00:01', 'book:base', -89_050),
      step('11:00:00', 'book:base', null),
    ])
    const call = (made: ReplayFill): ReplayFill => ({ ...made, leg: 1 })
    const put = fill('09:20:01', 'sell', 10_140, 'entry')
    const entered = call(fill('10:00:01', 'sell', 9_690, 'entry'))
    const reasons = (fills: ReplayFill[], clock: string) => bookBoxes(fills, book, at(clock)).map((box) => box.exit?.reason)
    expect(reasons([put, fill('10:00:01', 'buy', 11_510, 'signal'), entered], '10:30:00')[0]).toBe('signal')
    const late = fill('10:59:59', 'buy', 11_510, 'signal')
    expect(reasons([put, entered, late], '11:00:00')).toEqual(['signal', undefined])
    expect(reasons([put, entered, call(fill('11:00:01', 'buy', 9_900, 'overall_sl')), late], '11:00:01')).toEqual(['signal', 'overall_sl'])
  })

  it("says what a locked stop keeps in the book's own MTM, never a unit", () => {
    const book = bookOf([step('09:20:01', 'book:base', 0), step('09:20:01', 'book:stop', -150_000), step('11:00:00', 'book:stop', 110_000)])
    const [box] = bookBoxes([], book, at('12:00:00'))
    const lines = boxLines(box, at('12:00:00'), null)
    expect(lines).toContain('no target at entry, no risk left: the stop keeps ₹1,100.00 of MTM now')
    expect(lines.join(' ')).not.toContain('a unit')
  })
})

describe("the book's best so far on Strategy MTM", () => {
  const SECONDS = 6
  function climbing() {
    const steps = [step('09:20:01', 'book:base', 0), step('09:20:01', 'book:stop', -150_000)]
    const event = {
      from_start: true,
      defs: [],
      from_ts: at('09:20:01'),
      after: Array.from({ length: SECONDS - 1 }, () => 1),
      lines: { 'book:mtm': [-5_000, 12_000, 8_000, 20_000, 15_000, 25_000] },
      steps,
      marks: [],
    }
    return addLevels(EMPTY_BOOK, event)
  }

  it('steps up from the base at each new high of MTM and reads nothing after the replay second', () => {
    const [box] = bookBoxes([], climbing(), at('09:20:05'))
    expect(box.best).toEqual([
      { from: at('09:20:02'), to: at('09:20:04'), price: 120 },
      { from: at('09:20:04'), to: at('09:20:05'), price: 200 },
    ])
    expect(boxLines(box, at('09:20:05'), null)).toContain('best ₹200.00 of MTM so far')
  })

  it('reaches the newest high once the replay has read it, and is empty while MTM has never been above the base', () => {
    const [box] = bookBoxes([], climbing(), at('09:20:06'))
    expect(box.best.map((edge) => edge.price)).toEqual([120, 200, 250])
    expect(box.best.at(-1)).toEqual({ from: at('09:20:06'), to: at('09:20:06'), price: 250 })
    const [early] = bookBoxes([], climbing(), at('09:20:01'))
    expect(early.best).toEqual([])
    expect(boxLines(early, at('09:20:01'), null).join(' ')).not.toContain('best')
  })

  it('is no part of a leg box', () => {
    const [box] = legBoxes(FILLS, TRAILED, at('15:00:00'))
    expect(box.best).toEqual([])
  })
})

describe("the book's box of a strategy with no overall rule", () => {
  const MTM: LevelDef = { key: 'book:mtm', role: 'mtm', unit: 'paise', chart: { type: 'strategy_mtm' }, label: 'strategy MTM, gross', condition: null, part: null, clock: 'second' }
  const BASE: LevelDef = { ...MTM, key: 'book:base', role: 'base', label: 'overall base', clock: 'step' }
  function moving(defs: LevelDef[]) {
    const lines = { 'book:mtm': [0, 12_000, -4_000, 20_000, 20_000, 26_000] }
    return addLevels(EMPTY_BOOK, { from_start: true, defs, from_ts: at('09:20:00'), after: [1, 1, 1, 1, 1], lines, steps: [], marks: [] })
  }
  const other = (fill: ReplayFill): ReplayFill => ({ ...fill, leg: 1 })
  const TRADES = [
    fill('09:20:01', 'sell', 10_140, 'entry'),
    other(fill('09:20:01', 'sell', 9_140, 'entry')),
    other(fill('09:20:02', 'buy', 9_340, 'leg_sl')),
    fill('09:20:03', 'buy', 10_100, 'exit_time'),
    fill('09:20:05', 'sell', 10_200, 're_entry'),
  ]

  it('runs from zero, from the first leg filled to the last one closed, with the best so far and no stop or target', () => {
    const [first, second, ...more] = bookBoxes(TRADES, moving([MTM]), at('09:20:05'))
    expect(more).toEqual([])
    expect(first).toMatchObject({ leg: null, entry: 0, from: at('09:20:01'), to: at('09:20:03'), open: false, stops: [], targets: [] })
    expect(first.best.map((edge) => edge.price)).toEqual([120, 200])
    expect(first.exit?.reason).toBe('exit_time')
    expect(second).toMatchObject({ entry: 0, from: at('09:20:05'), to: at('09:20:05'), open: true, exit: null })
  })

  it('is drawn on no strategy with an overall rule before its book opens', () => {
    expect(bookBoxes(TRADES, moving([MTM, BASE]), at('09:20:05'))).toEqual([])
    expect(bookBoxes([], moving([MTM]), at('09:20:05'))).toEqual([])
  })
})
