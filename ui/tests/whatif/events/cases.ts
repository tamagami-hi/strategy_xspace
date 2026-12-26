import type { PictureAnswer, WhatIfOffer } from '../../../src/api/types/whatif'
import type { EarlierDay, EventStretch, Explained } from '../../../src/api/types/whatifEvents'
import { OFFER, PICTURE } from '../answers'
import { MINUTE, THREE } from '../timeAnswers'

const MINUTES_AN_HOUR = 60
const THREE_O_CLOCK = 15 * MINUTES_AN_HOUR

export function at(hours: number, minutes = 0) {
  return THREE + (hours * MINUTES_AN_HOUR + minutes - THREE_O_CLOCK) * MINUTE
}

export const TEN = at(10)
export const ELEVEN = at(11)
export const CLOSES = at(15, 30)

export const HELD: WhatIfOffer = {
  ...OFFER,
  days: { minutes: ['2023-02-08', '2023-02-01', '2023-03-15'], seconds: ['2022-12-07', '2023-02-08'] },
  refused: [{ day: '2022-09-30', reason: 'locked' }],
}

export function stretch(by: EventStretch['by'], from: number, to: number, changed: Partial<EventStretch> = {}): EventStretch {
  return { by, from_ts: from, to_ts: to, drawn_percent: 0.4, days: 8, further: 5, middle_times: 1.24, furthest_times: 2.1, ...changed }
}

export function earlierDay(day: string, changed: Partial<EarlierDay> = {}): EarlierDay {
  return { day, at_ts: Date.parse(`${day}T04:30:00Z`), words: 'RBI policy decision, 10:00', percent: null, went: [{ percent: 0.5, times: 1.3 }, { percent: 0.62, times: 0.9 }], ...changed }
}

const NOTHING = { is_monthly: null, gap: null, drawn_from: null, quarter_hour: null, stretches: [], days: [], missing: {} }

export const RBI: Explained = {
  ...NOTHING,
  kind: 'policy',
  at_ts: TEN,
  earlier: { days: 9, not_read: 2, without_a_minute: 1 },
  drawn_from: { days: 640, such: 5 },
  quarter_hour: { days: 8, middle_percent: 0.5, furthest_percent: 1.1 },
  stretches: [
    stretch('quarter_hour', TEN, at(10, 15), { further: 6, middle_times: 1.3, furthest_times: 2.5 }),
    stretch('hour', TEN, ELEVEN),
  ],
  days: [earlierDay('2023-02-08'), earlierDay('2022-12-07'), earlierDay('2022-09-30'), earlierDay('2022-08-05', { went: [null, { percent: 0.4, times: null }] })],
}

export const RBI_WITHOUT_A_MINUTE: Explained = {
  ...RBI,
  at_ts: null,
  quarter_hour: { days: 8, middle_percent: 0.5, furthest_percent: 1.1 },
  stretches: [],
  days: RBI.days.map((each) => ({ ...each, went: [] })),
  missing: { at_ts: 'minute_not_entered', stretches: 'minute_not_entered' },
}

export const RBI_OVER: Explained = { ...RBI, stretches: [], days: RBI.days.map((each) => ({ ...each, went: [] })), missing: { stretches: 'no_stretch_left' } }

export const BUDGET: Explained = {
  ...NOTHING,
  kind: 'budget',
  at_ts: ELEVEN,
  earlier: { days: 5, not_read: 0, without_a_minute: 0 },
  drawn_from: { days: 640, such: 5 },
  quarter_hour: { days: 5, middle_percent: 0.6, furthest_percent: 1.4 },
  stretches: [
    stretch('quarter_hour', ELEVEN, at(11, 15), { days: 5, further: 4 }),
    stretch('hour', ELEVEN, at(12), { days: 5, further: 4 }),
    stretch('close', ELEVEN, CLOSES, { days: 5, further: 4, middle_times: 2.13, furthest_times: 3.9 }),
  ],
  days: [earlierDay('2023-02-01', { words: 'Union Budget, 11:00', went: [{ percent: 0.6, times: 1.2 }, { percent: 1.1, times: 1.6 }, { percent: 2.4, times: 2.1 }] })],
}

export const ELECTION: Explained = {
  ...NOTHING,
  kind: 'election',
  at_ts: at(8),
  earlier: { days: 1, not_read: 0, without_a_minute: 0 },
  drawn_from: { days: 640, such: 1 },
  stretches: [stretch('close', at(9, 45), CLOSES, { days: 1, further: 1, middle_times: null, furthest_times: 1.8 })],
  days: [earlierDay('2019-05-23', { at_ts: Date.parse('2019-05-23T02:30:00Z'), words: 'General election results', went: [{ percent: 1.9, times: 1.8 }] })],
  missing: { middle_times: 'fewer_than_three_days' },
}

export const GAP: Explained = {
  ...NOTHING,
  kind: 'large_gap',
  at_ts: at(9, 15),
  gap: { percent: -1.3, times_usual: 1.92 },
  earlier: { days: 41, not_read: 0, without_a_minute: 0 },
  drawn_from: { days: 640, such: 12 },
  stretches: [stretch('close', at(9, 45), CLOSES, { days: 40, further: 22, middle_times: 1.1 })],
  days: [earlierDay('2023-02-01', { at_ts: null, words: null, percent: -1.45, went: [{ percent: 0.9, times: 1.1 }] })],
}

export const MONTHLY: Explained = {
  ...NOTHING,
  kind: 'monthly_expiry',
  at_ts: THREE,
  is_monthly: true,
  earlier: { days: 30, not_read: 0, without_a_minute: 0 },
  drawn_from: { days: 640, such: 30 },
  stretches: [stretch('close', THREE, CLOSES, { days: 30, further: 21, middle_times: 1.4 })],
}

export const LAST_HOUR: Explained = {
  ...MONTHLY,
  kind: 'last_hour_of_expiry',
  at_ts: at(14, 30),
  is_monthly: false,
  stretches: [stretch('close', at(14, 40), CLOSES, { days: 120, further: 61, middle_times: 1.0 })],
  earlier: { days: 120, not_read: 0, without_a_minute: 0 },
}

export const LAST_HALF_HOUR: Explained = { ...LAST_HOUR, kind: 'last_half_hour_of_expiry', at_ts: THREE, is_monthly: true }

export const FEW: Explained = {
  ...NOTHING,
  kind: 'few_days',
  at_ts: null,
  earlier: { days: 93, not_read: 0, without_a_minute: 0 },
  days: [earlierDay('2023-02-08', { at_ts: null, words: null, went: [] }), earlierDay('2022-09-30', { at_ts: null, words: null, went: [] })],
  missing: { stretches: 'the_paths_are_made_of_them' },
}

export const HALT: Explained = {
  ...NOTHING,
  kind: 'halt',
  at_ts: null,
  earlier: { days: 0, not_read: 0, without_a_minute: 0 },
  missing: { days: 'no_earlier_day', stretches: 'nothing_is_drawn_after' },
}

export const ALL: readonly Explained[] = [BUDGET, RBI, ELECTION, GAP, MONTHLY, LAST_HOUR, FEW, HALT]

export function pictureAt(minute: number, explained: readonly Explained[] | null | undefined, changed: Partial<PictureAnswer> = {}): PictureAnswer {
  return { ...PICTURE, minute_ts: minute, closes_ts: CLOSES, explained, ...changed }
}
