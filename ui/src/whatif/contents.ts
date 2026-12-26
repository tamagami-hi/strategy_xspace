import { counted } from '../format/counts'
import { type ChartSource, STRIKE_WORDS, type StrikeKind, isStrikeKind, sourceName } from '../replay/charts/source'
import type { ListedChart } from './remembered'

const PLAIN_KINDS = ['vix', 'atm_straddle', 'atm_iv'] as const

export type PlainKind = (typeof PLAIN_KINDS)[number]
export type Content = { kind: PlainKind } | { kind: StrikeKind; steps: number }

export interface Ladder {
  strikes: readonly number[]
  atm: number | null
}

const NO_START = 'The index is unknown at the start, so no strike can be counted from it.'
export const FIRST_CONTENTS: readonly Content[] = [{ kind: 'atm_straddle' }, { kind: 'atm_iv' }]

export function isPlainKind(kind: string): kind is PlainKind {
  return PLAIN_KINDS.some((each) => each === kind)
}

function sided(steps: number) {
  return steps < 0 ? 'below' : 'above'
}

export function distanceWords(steps: number) {
  return steps === 0 ? 'at the money at the start' : `${counted(Math.abs(steps), 'strikes')} ${sided(steps)} the money at the start`
}

function strikeAt(steps: number, { strikes, atm }: Ladder) {
  const middle = atm === null ? -1 : strikes.indexOf(atm)
  return middle < 0 ? undefined : strikes[middle + steps]
}

export function sourceOf(content: Content, ladder: Ladder): ChartSource | null {
  if (!('steps' in content)) {
    return content
  }
  const strike = strikeAt(content.steps, ladder)
  return strike === undefined ? null : { kind: content.kind, strike }
}

export function contentOf(source: ChartSource, { strikes, atm }: Ladder): Content | null {
  if (isPlainKind(source.kind)) {
    return { kind: source.kind }
  }
  if (!('strike' in source) || atm === null) {
    return null
  }
  const at = strikes.indexOf(source.strike)
  const middle = strikes.indexOf(atm)
  return at < 0 || middle < 0 ? null : { kind: source.kind, steps: at - middle }
}

export function whyNoSource(content: Content, ladder: Ladder): string | null {
  if (!('steps' in content) || sourceOf(content, ladder) !== null) {
    return null
  }
  if (ladder.atm === null) {
    return NO_START
  }
  return `This day lists no strike ${Math.abs(content.steps)} ${sided(content.steps)} the money at the start.`
}

export function contentName(content: Content, underlying: string, ladder: Ladder) {
  const source = sourceOf(content, ladder)
  if (source !== null || !('steps' in content)) {
    return sourceName(source ?? { kind: 'spot' }, underlying)
  }
  return `${underlying} ${STRIKE_WORDS[content.kind]}, ${distanceWords(content.steps)}`
}

export function pictureKey(source: ChartSource): string | null {
  if (source.kind === 'vix') {
    return null
  }
  return 'strike' in source ? `${source.kind}:${source.strike}` : source.kind
}

export function askedCharts(charts: readonly ListedChart[], near: ReadonlySet<string>, ladder: Ladder): string[] {
  const keys = charts.filter((chart) => near.has(chart.id)).flatMap(({ content }) => {
    const source = sourceOf(content, ladder)
    return (source && pictureKey(source)) ?? []
  })
  return [...new Set(keys)]
}

export function sameContent(one: Content, other: Content) {
  return one.kind === other.kind && ('steps' in one ? one.steps : 0) === ('steps' in other ? other.steps : 0)
}

function outwards(away: number): Content[] {
  return [
    { kind: 'ce', steps: away },
    { kind: 'pe', steps: -away },
  ]
}

export function nextContent(charts: readonly Pick<ListedChart, 'content'>[]): Content {
  const isShown = (offered: Content) => charts.some(({ content }) => sameContent(content, offered))
  const offered = [...FIRST_CONTENTS, ...charts.flatMap((_, away) => outwards(away))]
  return offered.find((each) => !isShown(each)) ?? { kind: 'atm_straddle' }
}

export function readContent(value: unknown): Content | null {
  const { kind, steps } = (value ?? {}) as { kind?: unknown; steps?: unknown }
  if (typeof kind !== 'string') {
    return null
  }
  if (isPlainKind(kind)) {
    return { kind }
  }
  return isStrikeKind(kind) && Number.isInteger(steps) ? { kind, steps: Number(steps) } : null
}
