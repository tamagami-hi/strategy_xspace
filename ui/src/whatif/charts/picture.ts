import type { Missing, PathEdges, PathLineName, PictureAnswer, Trusted, WhatIfPaise } from '../../api/types/whatif'
import type { ChartSource } from '../../replay/charts/source'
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
  ninety: PathEdges
  half: PathEdges
  middle: readonly Level[]
  lines: readonly DrawnLine[]
  grid: Counts | null
  outline: TimedEdges | null
  trace: TimedEdges | null
}

const PAISE_PER_RUPEE = 100
const COUNT = new Intl.NumberFormat('en-IN')
const PRICED: readonly ChartSource['kind'][] = ['spot', 'atm_straddle', 'straddle', 'ce', 'pe']
const VOLATILITIES: readonly ChartSource['kind'][] = ['vix', 'atm_iv', 'ce_iv', 'pe_iv']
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
const ROLLS = 'Each path changes to the strike at its own money, so this shows the decay, not what one straddle once bought or sold is worth. A dot under the real day marks a minute in which its own strike changed.'
const NO_PATHS_OF_VOLATILITY = "No path is drawn for a volatility: the options' prices on the paths hold it already."
const NOT_PRICED = 'No path is drawn here: the paths price the index and its options, and nothing else.'
const REASONS: Readonly<Record<string, string>> = {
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

export function levelsOf(values: readonly WhatIfPaise[]): Level[] {
  return values.map((value) => (value === null ? null : value / PAISE_PER_RUPEE))
}

export function pictureKey(source: ChartSource): string | null {
  if (!PRICED.includes(source.kind)) {
    return null
  }
  return 'strike' in source ? `${source.kind}:${source.strike}` : source.kind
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

function edgesOf({ lower, upper }: PathEdges): PathEdges {
  return { lower: levelsOf(lower), upper: levelsOf(upper) }
}

function timedEdges(edges: PathEdges, first: number | null, step: number): TimedEdges | null {
  return first === null ? null : { minutes: minutesFrom(first, edges.lower.length, step), ...edgesOf(edges) }
}

function placesPassed(since: number, minute: number, step: number) {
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
  const isSpot = source.kind === 'spot'
  return {
    minute,
    minutes: minutesFrom(minute, answer.minutes, step),
    edges: edgesOf(part.edges),
    ninety: edgesOf(part.bands.nine_in_ten),
    half: edgesOf(part.bands.half),
    middle: levelsOf(part.middle),
    lines: part.lines
      .filter((line) => line !== null)
      .map(({ line, values }) => ({ name: line, words: `${LINE_WORDS[line]}${values.at(-1) === null ? HALTS : ''}`, levels: levelsOf(values) })),
    grid: { from: grid.from / PAISE_PER_RUPEE, step: grid.step / PAISE_PER_RUPEE, counts: grid.counts, paths: answer.paths },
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
  if (VOLATILITIES.includes(source.kind)) {
    return NO_PATHS_OF_VOLATILITY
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
  const rolls = source.kind === 'atm_straddle' ? [ROLLS] : []
  return [...trustNote(trusted), ...rolls, ...openEdges(part.missing), ...(part.beyond_traded_strikes ? [BEYOND_STRIKES] : []), ...(part.without_a_price > 0 ? [unpriced] : [])]
}
