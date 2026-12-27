import type { Missing, PathEdges, PathLineName, PictureAnswer, Trusted, WhatIfPaise } from '../../api/types/whatif'
import { type ChartSource, isIv } from '../../replay/charts/source'
import { reasonWords } from '../reasonWords'
import type { Switches } from '../switches'

export type Level = WhatIfPaise

export interface TimedEdges extends PathEdges {
  minutes: readonly number[]
}

export interface Counts {
  from: number
  step: number
  counts: readonly (readonly number[])[]
  paths: number
}

export interface DrawnLine {
  name: PathLineName
  words: string
  levels: readonly Level[]
}

export interface Drawing {
  minute: number
  minutes: readonly number[]
  edges: PathEdges
  middle: readonly Level[]
  lines: readonly DrawnLine[]
  grid: Counts | null
  outline: TimedEdges | null
  trace: TimedEdges | null
}

const PAISE_PER_RUPEE = 100
const MILLIONTHS_PER_POINT = 10_000
const COUNT = new Intl.NumberFormat('en-IN')
const PRICED: readonly ChartSource['kind'][] = ['spot', 'atm_straddle', 'atm_iv', 'straddle', 'ce', 'pe', 'ce_iv', 'pe_iv']
const SPELLED: Partial<Record<ChartSource['kind'], string>> = { ce_iv: 'iv:ce', pe_iv: 'iv:pe' }
const NEEDED = ['values', 'edges', 'middle', 'lines', 'grid'] as const
const LINE_WORDS: Record<PathLineName, string> = {
  lower: 'Lower extreme',
  normal: 'Normal',
  upper: 'Upper extreme',
  added: 'Added line',
}
const HALTS = ', trading halts'
const NOT_PASSED = 'Test not passed'
const BEYOND_STRIKES = 'Beyond the last strike that traded at the start.'
const NO_PATHS_OF_VIX =
  'No path is drawn here: India VIX is a 30-day number made from expiries this page does not price. The at-the-money IV of the nearest expiry is there instead.'
const NOT_PRICED =
  'No path is drawn here: the paths price the index, its options and their IV, and nothing else.'
const REASONS: Readonly<Record<string, string>> = {
  part_of_the_settlement_is_known:
    'Not shown: in the last half hour part of the settlement is known, and a volatility read from what is left is far too high.',
  no_smile: 'No option around the index traded at this minute, so nothing is drawn.',
  no_index: 'The index has no price at this minute, so nothing is drawn.',
}

const EDGES: readonly (readonly [string, string])[] = [
  ['edges.upper', 'upper edge'],
  ['edges.middle', 'middle'],
  ['edges.lower', 'lower edge'],
]

function openEdges(missing: Missing) {
  const open = EDGES.flatMap(([field, words]) => {
    const reason = missing[field]
    return reason === undefined ? [] : [{ words, reason }]
  })
  return [...new Set(open.map(({ reason }) => reason))].map((reason) => {
    const parts = open.filter((each) => each.reason === reason).map(({ words }) => words)
    const named = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(', the ')} and the ${parts[parts.length - 1]}`
    return `The ${named} ${parts.length === 1 ? 'is' : 'are'} not known all the way: ${reasonWords(reason)}.`
  })
}

export function unitOf(source: ChartSource) {
  return isIv(source) ? MILLIONTHS_PER_POINT : PAISE_PER_RUPEE
}

export function levelsIn(unit: number, values: readonly WhatIfPaise[]): Level[] {
  return values.map((value) => (value === null ? null : value / unit))
}

export function pictureKey(source: ChartSource): string | null {
  if (!PRICED.includes(source.kind)) {
    return null
  }
  return 'strike' in source ? `${SPELLED[source.kind] ?? source.kind}:${source.strike}` : source.kind
}

function partOf({ charts }: PictureAnswer, source: ChartSource) {
  const key = pictureKey(source)
  return charts.find((chart) => chart.of === key)
}

function reasonOf(missing: Missing) {
  return NEEDED.map((field) => missing[field]).find((reason) => reason !== undefined)
}

function minutesFrom(first: number, count: number, step: number) {
  return Array.from({ length: count }, (_, at) => first + at * step)
}

function edgesIn(unit: number, { lower, upper }: PathEdges): PathEdges {
  return { lower: levelsIn(unit, lower), upper: levelsIn(unit, upper) }
}

function timedEdges(edges: PathEdges, first: number | null, step: number): TimedEdges | null {
  return first === null ? null : { minutes: minutesFrom(first, edges.lower.length, step), ...edgesIn(PAISE_PER_RUPEE, edges) }
}

export function placesPassed(since: number, minute: number, step: number) {
  return Math.max(0, Math.round((minute - since) / step))
}

function edgesAhead(first: PictureAnswer['first'], minute: number, step: number): TimedEdges | null {
  if (first === null) {
    return null
  }
  const passed = placesPassed(first.minute_ts, minute, step)
  return timedEdges({ lower: first.lower.slice(passed), upper: first.upper.slice(passed) }, minute, step)
}

export function drawingOf(answer: PictureAnswer, source: ChartSource): Drawing | null {
  const part = partOf(answer, source)
  const grid = part?.grid ?? null
  if (part === undefined || grid === null || reasonOf(part.missing) !== undefined) {
    return null
  }
  const { minute_ts: minute, step_ms: step, first, ago } = answer
  const unit = unitOf(source)
  const isSpot = source.kind === 'spot'
  return {
    minute,
    minutes: minutesFrom(minute, answer.minutes, step),
    edges: edgesIn(unit, part.edges),
    middle: levelsIn(unit, part.middle),
    lines: part.lines
      .filter((line) => line !== null)
      .map(({ line, values }) => ({ name: line, words: `${LINE_WORDS[line]}${values.at(-1) === null ? HALTS : ''}`, levels: levelsIn(unit, values) })),
    grid: { from: grid.from / unit, step: grid.step / unit, counts: grid.counts, paths: answer.paths },
    outline: isSpot ? edgesAhead(first, minute, step) : null,
    trace: isSpot ? timedEdges(ago, ago.from_ts, step) : null,
  }
}

export function switched(drawing: Drawing, { cloud, outline, trace }: Switches): Drawing {
  return {
    ...drawing,
    grid: cloud ? drawing.grid : null,
    outline: outline ? drawing.outline : null,
    trace: trace ? drawing.trace : null,
  }
}

export function whyNotDrawn(answer: PictureAnswer | null, source: ChartSource): string | null {
  if (source.kind === 'vix') {
    return NO_PATHS_OF_VIX
  }
  if (pictureKey(source) === null) {
    return NOT_PRICED
  }
  const reason = answer === null ? undefined : reasonOf(partOf(answer, source)?.missing ?? {})
  return reason === undefined ? null : (REASONS[reason] ?? `No paths are drawn here: ${reasonWords(reason)}.`)
}

export function trustNote(trusted: Trusted | undefined) {
  return trusted === false ? [NOT_PASSED] : []
}

export function notesOf(answer: PictureAnswer, source: ChartSource, trusted: Trusted | undefined): string[] {
  const part = partOf(answer, source)
  if (part === undefined || reasonOf(part.missing) !== undefined) {
    return []
  }
  const unpriced = `${COUNT.format(part.without_a_price)} of ${COUNT.format(answer.paths)} paths have no price here.`
  return [...trustNote(trusted), ...openEdges(part.missing), ...(part.beyond_traded_strikes ? [BEYOND_STRIKES] : []), ...(part.without_a_price > 0 ? [unpriced] : [])]
}
