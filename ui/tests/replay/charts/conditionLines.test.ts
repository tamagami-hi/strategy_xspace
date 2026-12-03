import { describe, expect, it } from 'vitest'
import type { LevelDef } from '../../../src/api/types/replay'
import { EMPTY_BOOK, addLevels } from '../../../src/replay/levelBook'
import { candleStart, originOf } from '../../../src/replay/charts/candles'
import { conditionLinesOf, conditionMarksOf, conditionName, isBySide, placedMarks } from '../../../src/replay/charts/conditionLines'

const DAY = Date.UTC(2026, 9, 26) - 19_800_000
const at = (clock: string) => {
  const [hours, minutes, seconds] = clock.split(':').map(Number)
  return DAY + ((hours * 60 + minutes) * 60 + seconds) * 1000
}

const TRAILING: LevelDef = {
  key: 'exit:0:0:right',
  role: 'trailing_line',
  unit: 'paise',
  chart: { type: 'atm_straddle' },
  label: '1.02 * ema(straddle("atm"), 3)',
  condition: 'exit:0',
  part: 0,
  clock: 'second',
}
const LEVEL: LevelDef = { ...TRAILING, key: 'exit:0:1:right', role: 'level', label: '5000', part: 1, clock: 'constant' }

const CLOCKS = ['09:15:00', '09:20:00', '09:20:01', '13:05:45', '13:59:59', '14:00:00']
const SECONDS = CLOCKS.map(at)
const BOOK = addLevels(EMPTY_BOOK, {
  from_start: true,
  defs: [TRAILING, LEVEL],
  from_ts: SECONDS[0],
  after: SECONDS.slice(1).map((second, index) => (second - SECONDS[index]) / 1000),
  lines: {
    'exit:0:0:right': [null, null, 20_321.8, 19_977.755_2, 21_619.937_6, 22_339.538_8],
    'exit:0:1:right': [500_000, null, null, null, null, null],
  },
  steps: [
    { ts: at('09:15:00'), key: 'exit:0:0:live', value: 0 },
    { ts: at('09:20:01'), key: 'exit:0:0:live', value: 1 },
    { ts: at('14:00:00'), key: 'exit:0:0:live', value: 0 },
  ],
  marks: [{ ts: at('13:59:59'), kind: 'exit', index: 0 }],
})

describe('the condition lines', () => {
  it('draw the trailing line in rupees, a gap until its EMA is known, live only while a leg is open', () => {
    const [line] = conditionLinesOf(BOOK, [TRAILING], at('14:00:00'), (ts) => ts)
    expect(line.label).toBe('trailing line 1.02 * ema(straddle("atm"), 3)')
    expect(line.points.map((point) => [point.value === null ? null : Math.round(point.value * 10_000) / 10_000, point.live])).toEqual([
      [null, false],
      [null, false],
      [203.218, true],
      [199.7776, true],
      [216.1994, true],
      [223.3954, false],
    ])
  })

  it('show nothing past the second shown, and a constant as a level to that second', () => {
    const lines = conditionLinesOf(BOOK, [TRAILING, LEVEL], at('13:05:45'), (ts) => ts)
    expect(lines[0].points.at(-1)?.ts).toBe(at('13:05:45'))
    expect(lines[1].points.map((point) => [point.ts, point.value])).toEqual([
      [at('09:15:00'), 5_000],
      [at('13:05:45'), 5_000],
    ])
  })

  it('draw a constant only once it is known at the second shown', () => {
    const late = addLevels(EMPTY_BOOK, {
      from_start: true,
      defs: [LEVEL],
      from_ts: SECONDS[0],
      after: [300],
      lines: { 'exit:0:1:right': [null, 500_000] },
      steps: [],
      marks: [],
    })
    expect(conditionLinesOf(late, [LEVEL], at('09:15:00'), (ts) => ts)[0].points).toEqual([])
    expect(conditionLinesOf(late, [LEVEL], at('09:20:00'), (ts) => ts)[0].points.map((point) => point.value)).toEqual([5_000])
  })

  it('mark the exit at 13:59:59 on the live line, with what fired in words', () => {
    const lines = conditionLinesOf(BOOK, [TRAILING], at('14:00:00'), (ts) => ts)
    const [mark] = conditionMarksOf(BOOK, [TRAILING], lines, at('14:00:00'))
    expect(mark.ts).toBe(at('13:59:59'))
    expect(mark.value).toBeCloseTo(216.199376, 6)
    expect(mark.spent).toBe(false)
    expect(mark.text).toBe('Exit 1 fired at 13:59:59 on its trailing line 1.02 * ema(straddle("atm"), 3) at 216.20')
    expect(conditionMarksOf(BOOK, [TRAILING], lines, at('13:59:58'))).toEqual([])
  })

  it('place the mark on the 13:59 one-minute candle, which holds 13:59:01 to 14:00:00', () => {
    const origin = originOf(at('09:15:00'))
    const startOf = (ts: number) => candleStart(ts, origin, 60)
    const lines = conditionLinesOf(BOOK, [TRAILING], at('14:00:00'), startOf)
    const [mark] = placedMarks(conditionMarksOf(BOOK, [TRAILING], lines, at('14:00:00')), startOf)
    expect(mark.ts).toBe(at('13:59:00'))
    expect(lines[0].points.find((point) => point.ts === at('13:59:00'))?.value).toBeCloseTo(223.395388, 6)
  })
})

describe('the lines turned on', () => {
  it('are the only lines drawn, each keeping the colour slot it has among all the lines of its chart', () => {
    const shown = conditionLinesOf(BOOK, [TRAILING, LEVEL], at('14:00:00'), (ts) => ts, new Set([LEVEL.key]))
    expect(shown.map((line) => [line.key, line.slot])).toEqual([[LEVEL.key, 1]])
    expect(conditionLinesOf(BOOK, [TRAILING, LEVEL], at('14:00:00'), (ts) => ts).map((line) => line.slot)).toEqual([0, 1])
    expect(conditionLinesOf(BOOK, [TRAILING, LEVEL], at('14:00:00'), (ts) => ts, new Set())).toEqual([])
  })

  it('carry the mark of what fired on a line of its condition that is drawn, and no mark when none is', () => {
    const shown = conditionLinesOf(BOOK, [TRAILING, LEVEL], at('14:00:00'), (ts) => ts, new Set([LEVEL.key]))
    const [mark] = conditionMarksOf(BOOK, [TRAILING, LEVEL], shown, at('14:00:00'))
    expect(mark.value).toBe(5_000)
    expect(mark.text).toBe('Exit 1 fired at 13:59:59 on its level 5000 at 5,000.00')
    expect(conditionMarksOf(BOOK, [TRAILING, LEVEL], [], at('14:00:00'))).toEqual([])
  })
})

describe('a ladder of first_known lines', () => {
  const RUNG = (at: number, label: string): LevelDef => ({ ...TRAILING, key: `exit:0:0:right:rung:${at}`, role: 'rung', label, clock: 'changes' })
  const LADDER = addLevels(EMPTY_BOOK, {
    from_start: true,
    defs: [TRAILING, RUNG(0, '55 min'), RUNG(1, '13 min')],
    from_ts: SECONDS[0],
    after: SECONDS.slice(1).map((second, index) => (second - SECONDS[index]) / 1000),
    lines: {
      'exit:0:0:right': [null, null, 20_000, 21_000, 21_500, 21_600],
      'exit:0:0:right:rung:0': [null, null, null, 21_000, null, 21_600],
      'exit:0:0:right:rung:1': [null, null, 20_000, 20_500, 20_700, null],
    },
    steps: [
      { ts: at('09:20:01'), key: 'exit:0:0:live', value: 1 },
      { ts: at('09:20:01'), key: 'exit:0:0:right:chosen', value: 1 },
      { ts: at('13:05:45'), key: 'exit:0:0:right:chosen', value: 0 },
    ],
    marks: [],
  })

  it('draws each rung from the second it is known, only where it changed, labelled by its length', () => {
    const lines = conditionLinesOf(LADDER, LADDER.defs, at('14:00:00'), (ts) => ts)
    const rung = lines.find((line) => line.key === 'exit:0:0:right:rung:0')
    expect(rung?.label).toBe('55 min')
    expect(rung?.points.map((point) => [point.ts, point.value])).toEqual([
      [at('13:05:45'), 210],
      [at('14:00:00'), 216],
    ])
  })

  it('colours the trailing line by the rung it reads, so the step to the longer rung shows', () => {
    const [trailing] = conditionLinesOf(LADDER, [TRAILING], at('14:00:00'), (ts) => ts)
    expect(trailing.points.filter((point) => point.value !== null).map((point) => point.rung)).toEqual([1, 0, 0, 0])
  })
})

describe("a side's own exit", () => {
  const OWN: LevelDef = { ...TRAILING, key: 'side_exit:0:1:0:right', condition: 'side_exit:0:1' }
  const ENTRY: LevelDef = { ...TRAILING, key: 'entry:1:0:right', role: 'entry_line', condition: 'entry:1' }
  const OWN_BOOK = addLevels(EMPTY_BOOK, {
    from_start: true,
    defs: [ENTRY, OWN],
    from_ts: SECONDS[0],
    after: SECONDS.slice(1).map((second, index) => (second - SECONDS[index]) / 1000),
    lines: {
      'entry:1:0:right': [null, null, 20_321.8, 19_977.755_2, 21_619.937_6, 22_339.538_8],
      'side_exit:0:1:0:right': [null, null, 20_321.8, 19_977.755_2, 21_619.937_6, 22_339.538_8],
    },
    steps: [
      { ts: at('09:20:01'), key: 'side_exit:0:1:0:live', value: 1 },
      { ts: at('14:00:00'), key: 'side_exit:0:1:0:live', value: 0 },
    ],
    marks: [
      { ts: at('13:05:45'), kind: 'entry', side: 1 },
      { ts: at('13:59:59'), kind: 'exit', index: 1 },
    ],
  })

  it('is named by its side, and a side entry by its side first once a side has exits of its own', () => {
    expect(conditionName('side_exit:0:1')).toBe('Side 1 exit')
    expect(conditionName('side_exit:1:2', true)).toBe('Side 2 exit')
    expect(conditionName('exit:0', true)).toBe('Exit 1')
    expect(conditionName('entry:1', true)).toBe('Side 2 entry')
    expect(conditionName('entry:1')).toBe('Entry, side 2')
    expect(conditionName('exit:0')).toBe('Exit 1')
    expect(isBySide([TRAILING, ENTRY])).toBe(false)
    expect(isBySide([TRAILING, ENTRY, OWN])).toBe(true)
  })

  it('takes the exit marked by its index, in force while its own legs are open, told by its side', () => {
    const lines = conditionLinesOf(OWN_BOOK, [OWN], at('14:00:00'), (ts) => ts)
    expect(lines[0].points.filter((point) => point.live).map((point) => point.ts)).toEqual([at('09:20:01'), at('13:05:45'), at('13:59:59')])
    const marks = conditionMarksOf(OWN_BOOK, [ENTRY, OWN], conditionLinesOf(OWN_BOOK, [ENTRY, OWN], at('14:00:00'), (ts) => ts), at('14:00:00'))
    expect(marks.map((mark) => mark.text)).toEqual([
      'Side 2 entry fired at 13:05:45 on its entry line 1.02 * ema(straddle("atm"), 3) at 199.78',
      'Side 1 exit fired at 13:59:59 on its trailing line 1.02 * ema(straddle("atm"), 3) at 216.20',
    ])
    expect(conditionMarksOf(OWN_BOOK, [ENTRY], conditionLinesOf(OWN_BOOK, [ENTRY], at('14:00:00'), (ts) => ts), at('14:00:00'))).toHaveLength(1)
  })
})
