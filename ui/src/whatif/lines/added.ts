import type { AddedLine } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { DAY_REASONS, type LineKind, type NamedDay } from './words'

export type TargetBy = 'level' | 'above' | 'below'

export interface LineDraft {
  kind: LineKind
  which: string
  by?: TargetBy
  level: string
  at: string
  percent: string
  date: string
  sized: boolean
  gap: boolean
}

export interface LineSpan {
  day: string
  after_ts: number
  closes_ts: number
  index_paise: number | null
}

export type DraftField = 'level' | 'at' | 'date'
export type DraftRead = { line: AddedLine } | { problem: string; field: DraftField }

const MINUTE_MS = 60_000
const PAISE_PER_RUPEE = 100
const THE_DAY_ITSELF = 'this is the day itself'
const CAME_LATER = 'it came after this day, so nothing of it was known yet'

export function firstDraft({ closes_ts: closes }: LineSpan): LineDraft {
  return { kind: 'ordinary', which: '5', by: 'level', level: '', at: istTime(closes), percent: '-3', date: '', sized: true, gap: false }
}

function timeOn(day: string, clock: string) {
  return Date.parse(`${day}T${clock}:00+05:30`)
}

export function levelOf({ by = 'level', level }: LineDraft, index: number | null): number | string {
  const given = Math.round(Number(level) * PAISE_PER_RUPEE)
  if (by === 'level') {
    return given > 0 ? given : 'Give the level the index is to reach.'
  }
  if (!(given > 0)) {
    return `Give how many points ${by} the present price.`
  }
  if (index === null) {
    return 'The index has no price at this minute, so points cannot be counted from it. Give a level.'
  }
  const reached = by === 'above' ? index + given : index - given
  return reached > 0 ? reached : 'That many points below lies under zero.'
}

function targetOf(draft: LineDraft, { day, after_ts: after, closes_ts: closes, index_paise: index }: LineSpan): DraftRead {
  const paise = levelOf(draft, index)
  if (typeof paise === 'string') {
    return { problem: paise, field: 'level' }
  }
  const { at } = draft
  const ts = timeOn(day, at)
  if (!(ts > after && ts <= closes)) {
    return { problem: `Choose a minute from ${istTime(after + MINUTE_MS)} to ${istTime(closes)}.`, field: 'at' }
  }
  return { line: { kind: 'target', level_paise: paise, at_ts: ts } }
}

export function lineOf(draft: LineDraft, span: LineSpan): DraftRead {
  switch (draft.kind) {
    case 'ordinary':
      return { line: { kind: 'ordinary', which: Number(draft.which) } }
    case 'target':
      return targetOf(draft, span)
    case 'move':
      return { line: { kind: 'move', percent: Number(draft.percent) } }
    default:
      return draft.date === ''
        ? { problem: 'Choose a named day.', field: 'date' }
        : { line: { kind: 'day', date: draft.date, sized: draft.sized, gap: draft.gap } }
  }
}

function whyKept({ day, reason }: NamedDay, start: string) {
  if (day === start) {
    return THE_DAY_ITSELF
  }
  if (day > start) {
    return CAME_LATER
  }
  return reason === undefined ? null : DAY_REASONS[reason]
}

export function namedDays(named: readonly NamedDay[], start: string) {
  const read = named.map((each) => ({ each, why: whyKept(each, start) }))
  return {
    offered: read.filter(({ why }) => why === null).map(({ each }) => each),
    kept: read.flatMap(({ each: { day, words }, why }) => (why === null ? [] : [{ day, words, why }])),
  }
}
