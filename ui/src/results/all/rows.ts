import type { Metrics } from '../../api/types'
import type { AnalysisItem, AnalysisReport } from '../../api/types/analyses'
import { groupOfItem, GROUP_ORDER, isWorkersOwn, itemLabel, itemPlace } from '../analysisLabels'
import { intervalText as itemRange, methodText, valueText } from '../analysisValues'
import { countText } from '../../format/counts'
import { tradeUnit } from '../../format/positions'
import { ENGINE_SECTIONS } from '../categories'
import { plainRange, reasonOf } from '../risk/likely'
import { methodOf } from '../tips'
import { intervalText, metricOf } from '../Tiles'
import { sentence } from '../summary/words'
import { type TileBasis, type TileLine, metricTile } from '../tileViews'

type Items = AnalysisReport['items']

export interface FigureRow {
  key: string
  name: string
  value: string
  tone?: string
  range: string
  isRange: boolean
  counted: string
  how: string
}

export interface FigureGroup {
  title: string
  rows: FigureRow[]
}

export interface Nothing {
  key: string
  name: string
  why: string
}

const RANGED: Record<string, readonly string[]> = {
  net_pnl: ['bootstrap.net_pnl', 'scorecard.net_pnl'],
  sharpe: ['scorecard.sharpe', 'bootstrap.sharpe'],
  calmar: ['scorecard.calmar', 'bootstrap.calmar'],
  max_drawdown: ['scorecard.max_drawdown', 'bootstrap.max_drawdown'],
  es_95: ['bootstrap.es_95'],
  psr_0: ['scorecard.psr_0', 'bootstrap.psr_0'],
  min_trl: ['scorecard.min_trl', 'bootstrap.min_trl'],
}
const FOLDED = new Set(Object.values(RANGED).flat())
const ALSO_FOLDED = new Set(['scorecard.sessions', 'scorecard.enough_data', 'tail.worst_day'])
const RANGED_APART: Record<string, string> = { max_drawdown: 'montecarlo.days.max_drawdown' }
const INTERVAL = /^interval /
const ONE_LOT = ['net_pnl_per_lot', 'expectancy_trade'] as const

function sameAsAverage(key: string, metrics: Metrics) {
  const [perLot, average] = ONE_LOT.map((name) => metricOf(metrics, name)?.value)
  return key === ONE_LOT[0] && typeof perLot === 'number' && perLot === average
}

function firstSaid(items: AnalysisItem[], text: (item: AnalysisItem) => string | null) {
  return items.map(text).find((said) => said !== null) ?? null
}

function rangeOf(key: string, metrics: Metrics, items: Items) {
  const own = metricOf(metrics, key)
  const apart = items[RANGED_APART[key] ?? ''] !== undefined
  const given = apart ? [] : (RANGED[key] ?? []).flatMap((each) => items[each] ?? [])
  const range = (own ? intervalText(own) : null) ?? firstSaid(given, plainRange)
  return { range: range ?? firstSaid(given, reasonOf) ?? '', isRange: range !== null }
}

function engineRow(line: TileLine, metrics: Metrics, basis: TileBasis, items: Items): FigureRow {
  const [key] = line
  const { label, value, sample, more = [], tone } = metricTile(line, metrics, basis)
  const method = methodOf(key, metrics.labels, tradeUnit(metrics))
  const notes = more.filter((each): each is string => each !== null && each !== '' && !INTERVAL.test(each))
  return { key, name: label, value, tone, ...rangeOf(key, metrics, items), counted: sample, how: [method, ...notes.map((note) => `${sentence(note)}.`)].join(' ') }
}

function engineGroups(metrics: Metrics, basis: TileBasis, items: Items): FigureGroup[] {
  return ENGINE_SECTIONS.map(({ title, lines }) => ({
    title,
    rows: lines.filter(([key]) => !sameAsAverage(key, metrics)).map((line) => engineRow(line, metrics, basis, items)),
  }))
}

function isNothing(item: AnalysisItem) {
  return item.value === null || (item.value === 0 && reasonOf(item) !== null)
}

function shownItems(items: Items) {
  return Object.entries(items)
    .filter(([key]) => isWorkersOwn(key) && !FOLDED.has(key) && !ALSO_FOLDED.has(key))
    .toSorted(([left], [right]) => itemPlace(left) - itemPlace(right))
}

function itemRow([key, item]: [string, AnalysisItem]): FigureRow {
  const range = itemRange(key, item)
  return {
    key,
    name: itemLabel(key),
    value: valueText(key, item),
    range,
    isRange: range !== '' && plainRange(item) !== null,
    counted: item.n === undefined ? '' : countText(item.n),
    how: methodText(item, key),
  }
}

function itemGroups(items: Items): FigureGroup[] {
  const found = shownItems(items).filter(([, item]) => !isNothing(item))
  return GROUP_ORDER.map((title) => ({
    title,
    rows: found.filter(([key]) => groupOfItem(key) === title).map(itemRow),
  }))
}

export function figureGroups(metrics: Metrics | undefined, basis: TileBasis, items: Items): FigureGroup[] {
  const engine = metrics === undefined ? [] : engineGroups(metrics, basis, items)
  const own = itemGroups(items)
  const titles = new Set(engine.map((group) => group.title))
  const joined = engine.map((group) => ({ ...group, rows: [...group.rows, ...own.filter(({ title }) => title === group.title).flatMap(({ rows }) => rows)] }))
  return [...joined, ...own.filter((group) => !titles.has(group.title))].filter((group) => group.rows.length > 0)
}

export function nothingToShow(items: Items): Nothing[] {
  return shownItems(items)
    .filter(([, item]) => isNothing(item))
    .map(([key, item]) => ({ key, name: itemLabel(key), why: reasonOf(item) ?? 'unknown' }))
}

function matches(text: string, words: readonly string[]) {
  const low = text.toLowerCase()
  return words.every((word) => low.includes(word))
}

export function found(groups: FigureGroup[], asked: string): FigureGroup[] {
  const words = asked.toLowerCase().split(/\s+/).filter(Boolean)
  return groups
    .map((group) => ({
      ...group,
      rows: group.rows.filter((row) => matches(`${group.title} ${row.name} ${row.how}`, words)),
    }))
    .filter((group) => group.rows.length > 0)
}

export function countOf(groups: readonly FigureGroup[]) {
  return groups.reduce((sum, group) => sum + group.rows.length, 0)
}
