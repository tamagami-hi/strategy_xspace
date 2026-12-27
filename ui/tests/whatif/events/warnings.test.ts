import { describe, expect, it } from 'vitest'
import type { Explained } from '../../../src/api/types/whatifEvents'
import type { ChartSource } from '../../../src/replay/charts/source'
import { warningsFor } from '../../../src/whatif/events/warnings'
import { ALL, BUDGET, ELECTION, FEW, GAP, HALT, LAST_HALF_HOUR, LAST_HOUR, MONTHLY, RBI, RBI_OVER, RBI_WITHOUT_A_MINUTE, TEN, at, pictureAt, stretch } from './cases'

const SPOT: ChartSource = { kind: 'spot' }
const PUT: ChartSource = { kind: 'pe', strike: 2_000_000 }
const QUARTER_TO_TEN = at(9, 45)

function said(explained: Explained, minute = QUARTER_TO_TEN, source = SPOT, halted = 3) {
  const picture = pictureAt(minute, [explained], { halted: { paths: halted, from_ts: minute } })
  return warningsFor(picture, source).map(({ head, rest }) => `${head}${rest}`)
}

describe('the short warnings in the frame of a chart', () => {
  it.each([
    ['a Budget day', BUDGET, 'Budget day: these paths are too calm. On 5 earlier Budget days the index moved 2.1 times as far as drawn. Look at them.'],
    ['an RBI day', RBI, 'The RBI decides at 10:00: on 8 earlier RBI days the index moved 1.2 times as far as drawn within the hour after it. Look at them.'],
    ['an RBI day without its minute', RBI_WITHOUT_A_MINUTE, 'The RBI decides today: these paths do not know it. Look at the earlier ones.'],
    ['an election day', ELECTION, 'The votes are counted today: these paths do not know it. Look at the earlier ones.'],
    ['a large gap', GAP, 'Large gap this morning: 41 such days in the history.'],
    ['a monthly expiry', MONTHLY, "Monthly expiry: its last half hour moves further than a weekly one's. The paths draw it so, and that has not passed its test yet."],
    ['few days', FEW, 'Few days: this rests on 93 past days.'],
    ['halts', HALT, '3 of 2,000 paths reach a trading halt.'],
  ])("say the plan's sentence for %s, with the answer's count", (_, explained, words) => {
    expect(said(explained)).toEqual([words])
  })

  it('count anew with every answer', () => {
    const stretches = [stretch('hour', TEN, at(11), { days: 31, middle_times: 0.8 })]
    expect(said({ ...RBI, stretches })).toEqual(['The RBI decides at 10:00: on 31 earlier RBI days the index moved 0.8 times as far as drawn within the hour after it. Look at them.'])
    expect(said({ ...GAP, earlier: { days: 1, not_read: 0, without_a_minute: 0 } })).toEqual(['Large gap this morning: 1 such day in the history.'])
    expect(said({ ...GAP, earlier: { days: 0, not_read: 0, without_a_minute: 0 } })).toEqual(['Large gap this morning: no such day in the history.'])
    expect(said(HALT, QUARTER_TO_TEN, SPOT, 1)).toEqual(['1 of 2,000 paths reaches a trading halt.'])
  })

  it('call the paths too calm only where the earlier days went further than drawn', () => {
    const stretches = [stretch('close', at(11), at(15, 30), { days: 5, middle_times: 0.93 })]
    expect(said({ ...BUDGET, stretches })).toEqual(['Budget day: on 5 earlier Budget days the index moved 0.9 times as far as drawn. Look at them.'])
  })

  it('show no figure from one or two days, and point at no earlier day where none is held', () => {
    const few = (each: Explained, days: number): Explained => ({
      ...each,
      earlier: { days, not_read: 0, without_a_minute: 0 },
      stretches: each.stretches.map((of) => ({ ...of, days, further: days, middle_times: null })),
    })
    expect(said(few(BUDGET, 2))).toEqual(['Budget day: these paths do not know it. Look at the earlier ones.'])
    expect(said(few(RBI, 2))).toEqual(['The RBI decides today: these paths do not know it. Look at the earlier ones.'])
    expect(said(few(RBI, 0))).toEqual(['The RBI decides today: these paths do not know it.'])
    expect(said(few(ELECTION, 0))).toEqual(['The votes are counted today: these paths do not know it.'])
  })

  it('speak of the hour after the decision alone: of what is left of it, and not at all once it is over', () => {
    const left = { ...RBI, stretches: [stretch('hour', at(10, 20), at(11))] }
    expect(said(left, at(10, 20))).toEqual(['The RBI decided at 10:00: on 8 earlier RBI days the index moved 1.2 times as far as drawn in what is left of the hour after it. Look at them.'])
    expect(said(RBI_OVER, at(11, 5))).toEqual([])
  })

  it('stand with the chart they are about: the index with the spot, the prices of the last hour with every price', () => {
    const picture = pictureAt(QUARTER_TO_TEN, [...ALL, LAST_HALF_HOUR], { halted: { paths: 3, from_ts: null } })
    expect(warningsFor(picture, SPOT).map(({ kind }) => kind)).toEqual(['budget', 'policy', 'election', 'large_gap', 'monthly_expiry', 'few_days', 'halt'])
    expect(warningsFor(picture, PUT).map(({ kind }) => kind)).toEqual(['last_hour_of_expiry', 'last_half_hour_of_expiry'])
    expect(warningsFor(picture, { kind: 'vix' })).toEqual([])
    const words = 'The last hour of an expiry day was judged by no mark: nothing vouches for these prices.'
    expect([said(LAST_HOUR, at(14, 40), PUT), said(LAST_HALF_HOUR, at(15), PUT)]).toEqual([[words], [words]])
  })

  it('are none without a picture, without an answer of them and on an ordinary day', () => {
    expect([null, pictureAt(TEN, undefined), pictureAt(TEN, null), pictureAt(TEN, [])].map((picture) => warningsFor(picture, SPOT))).toEqual([[], [], [], []])
  })
})
