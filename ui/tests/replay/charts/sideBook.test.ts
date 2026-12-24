import { describe, expect, it } from 'vitest'
import type { LevelDef, LevelStepRow } from '../../../src/api/types/replay'
import { bookBoxes } from '../../../src/replay/charts/boxes'
import { mtmSeries } from '../../../src/replay/charts/paneLevels'
import { bookSides, sideBook } from '../../../src/replay/charts/sideBook'
import { EMPTY_BOOK, type LevelBook, addLevels } from '../../../src/replay/levelBook'

const DAY = Date.UTC(2026, 10, 23) - 19_800_000
const at = (clock: string) => {
  const [hours, minutes, seconds] = clock.split(':').map(Number)
  return DAY + ((hours * 60 + minutes) * 60 + seconds) * 1000
}

function book(key: string, role: string, unit: LevelDef['unit'] = 'paise', condition: string | null = null): LevelDef {
  return { key, role, unit, chart: { type: 'strategy_mtm' }, label: key, condition, part: null, clock: 'step' }
}

const DEFS: LevelDef[] = [
  { ...book('book:mtm', 'mtm'), clock: 'second' },
  book('book:base', 'base'),
  book('book:stop', 'stop'),
  book('book:max_loss', 'max_loss'),
  book('book:side', 'book_side', 'number'),
  { ...book('book:mtm:0:right', 'level', 'paise', 'exit:0'), part: 0, clock: 'constant' },
  { ...book('entry:0:0:holds', 'holds', 'bool', 'entry:0'), chart: { type: 'condition', key: 'entry:0:0' } },
  { ...book('entry:1:0:holds', 'holds', 'bool', 'entry:1'), chart: { type: 'condition', key: 'entry:1:0' } },
]

const CLOCKS = ['09:30:00', '09:30:01', '09:32:00', '09:33:19', '09:33:20', '09:35:00', '09:38:05', '09:38:06', '09:38:07']
const SECONDS = CLOCKS.map(at)
const DAY_MTM = [0, 0, 12_000, -89_050, -89_050, -139_050, -269_050, -283_400, -283_400]
const CALL_STOP = -1_815.125

function step(clock: string, key: string, value: number | null): LevelStepRow {
  return { ts: at(clock), key, value }
}

const SPIKE_PAIR = addLevels(EMPTY_BOOK, {
  from_start: true,
  defs: DEFS,
  from_ts: SECONDS[0],
  after: SECONDS.slice(1).map((second, index) => (second - SECONDS[index]) / 1000),
  lines: { 'book:mtm': DAY_MTM, 'book:mtm:0:right': [-500_000, null, null, null, null, null, null, null, null] },
  steps: [
    step('09:30:00', 'book:max_loss', -500_000),
    step('09:30:01', 'book:side', 0),
    step('09:30:01', 'book:base', 0),
    step('09:30:01', 'book:stop', -150_000),
    step('09:32:00', 'book:stop', -100_000),
    step('09:33:20', 'book:side', 1),
    step('09:33:20', 'book:base', -89_050),
    step('09:33:20', 'book:stop', -89_050 + CALL_STOP * 100),
    step('09:38:07', 'book:side', null),
    step('09:38:07', 'book:base', null),
    step('09:38:07', 'book:stop', null),
  ],
  marks: [],
})

describe("a side's own book on Strategy MTM, the spike pair of 23 Nov", () => {
  it('offers each side that has a book of its own, and none for one shared book', () => {
    expect(bookSides(SPIKE_PAIR)).toEqual([0, 1])
    const shared: LevelBook = { ...SPIKE_PAIR, defs: DEFS.filter((def) => def.key !== 'book:side'), steps: SPIKE_PAIR.steps.filter((row) => row.key !== 'book:side') }
    expect(bookSides(shared)).toEqual([])
  })

  it("draws the call's MTM from 0 at its entry at 09:33:20 to -1,943.50 at 09:38:06, without the put's -890.50", () => {
    expect(mtmSeries(sideBook(SPIKE_PAIR, 1)).value).toEqual([null, null, null, null, 0, -500, -1_800, -1_943.5, null])
    expect(mtmSeries(sideBook(SPIKE_PAIR, 0)).value).toEqual([null, 0, 120, -890.5, null, null, null, null, null])
    expect(mtmSeries(SPIKE_PAIR).value).toEqual(DAY_MTM.map((paise) => paise / 100))
  })

  it("boxes the call's book from 0 with its stop at -1,815.13, half its premium of 3,630.25, and the put's with its trail", () => {
    const [call] = bookBoxes([], sideBook(SPIKE_PAIR, 1), at('09:38:07'))
    expect(call).toMatchObject({ entry: 0, from: at('09:33:20'), to: at('09:38:07'), open: false })
    expect(call.stops).toEqual([{ from: at('09:33:20'), to: at('09:38:07'), price: CALL_STOP }])
    const [put] = bookBoxes([], sideBook(SPIKE_PAIR, 0), at('09:38:07'))
    expect(put).toMatchObject({ entry: 0, from: at('09:30:01'), to: at('09:33:20'), steps: 1 })
    expect(put.stops.map(({ price }) => price)).toEqual([-1_500, -1_000])
    expect(bookBoxes([], SPIKE_PAIR, at('09:38:07'))).toHaveLength(2)
  })

  it("closes each side's box with its own leg's fill, the put bought back in the second the call is sold", () => {
    const filled = (clock: string, leg: number, side: 'buy' | 'sell', reason: string) => ({ ts: at(clock), leg, key: `leg ${leg}`, side, qty: 65, price_paise: 10_000, reason })
    const fills = [
      filled('09:30:01', 0, 'sell', 'entry'),
      filled('09:33:20', 0, 'buy', 'signal'),
      filled('09:33:20', 1, 'sell', 'entry'),
      filled('09:38:07', 1, 'buy', 'overall_sl'),
    ]
    const reasons = (book: LevelBook) => bookBoxes(fills, book, at('09:38:07')).map((box) => box.exit?.reason)
    expect(reasons(sideBook(SPIKE_PAIR, 0))).toEqual(['signal'])
    expect(reasons(sideBook(SPIKE_PAIR, 1))).toEqual(['overall_sl'])
  })

  it("keeps only the book's own levels: the daily limits and the conditions' lines read the whole day", () => {
    expect(sideBook(SPIKE_PAIR, 1).defs.map((def) => def.key)).toEqual(['book:mtm', 'book:base', 'book:stop'])
  })
})

describe("each side's own stop on its book (SPEC-19)", () => {
  const OWN_STOPS = addLevels(EMPTY_BOOK, {
    from_start: true,
    defs: DEFS,
    from_ts: SECONDS[0],
    after: SECONDS.slice(1).map((second, index) => (second - SECONDS[index]) / 1000),
    lines: { 'book:mtm': DAY_MTM },
    steps: [
      step('09:30:01', 'book:side', 0),
      step('09:30:01', 'book:base', 0),
      step('09:30:01', 'book:stop', -200_000),
      step('09:33:20', 'book:side', 1),
      step('09:33:20', 'book:base', -200_000),
      step('09:33:20', 'book:stop', -200_000 - 225_000),
      step('09:38:07', 'book:side', null),
      step('09:38:07', 'book:base', null),
      step('09:38:07', 'book:stop', null),
    ],
    marks: [],
  })

  it("draws the put's stop at half its ₹4,000 premium and the call's at three quarters of its own ₹3,000", () => {
    const stops = (side: number) => bookBoxes([], sideBook(OWN_STOPS, side), at('09:38:07')).flatMap((box) => box.stops.map(({ price }) => price))
    expect(stops(0)).toEqual([-2_000])
    expect(stops(1)).toEqual([-2_250])
  })
})
