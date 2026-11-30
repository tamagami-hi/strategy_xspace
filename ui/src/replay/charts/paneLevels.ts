import type { Instrument, LevelChartRef, LevelDef, ReplayFill } from '../../api/types/replay'
import type { LevelBook } from '../levelBook'
import type { DaySeries } from './daySeries'
import type { InstrumentsOf } from '../useInstrumentsOf'
import { type PositionBox, bookBoxes, legBoxes } from './boxes'
import { isFree } from './freeLevels'
import { type ChartSource, holds } from './source'

const SLOTS = ['current', 'mid', 'far'] as const

export interface PaneLevels {
  boxes: PositionBox[]
  free: LevelDef[]
}

export const NO_LEVELS: PaneLevels = { boxes: [], free: [] }

function legsOn(source: ChartSource, fills: readonly ReplayFill[], instruments: InstrumentsOf): Set<number> {
  const on = fills.filter((fill) => {
    const instrument = instruments.get(fill.security_id)
    return instrument !== undefined && instrument !== null && holds(source, instrument)
  })
  return new Set(on.map((fill) => fill.leg))
}

function strikeOn(source: ChartSource, kind: string, strike: number | null) {
  return source.kind === kind && 'strike' in source && source.strike === strike
}

export function isOnChart(
  chart: LevelChartRef,
  source: ChartSource,
  legs: ReadonlySet<number>,
  futures: readonly Instrument[],
): boolean {
  switch (chart.type) {
    case 'leg':
      return legs.has(chart.leg)
    case 'strategy_mtm':
    case 'spot':
    case 'vix':
    case 'atm_straddle':
    case 'atm_iv':
      return source.kind === chart.type
    case 'straddle':
      return strikeOn(source, 'straddle', chart.strike_paise)
    case 'option':
      return strikeOn(source, chart.side === 'CE' ? 'ce' : 'pe', chart.strike_paise)
    case 'option_iv':
      return strikeOn(source, chart.side === 'CE' ? 'ce_iv' : 'pe_iv', chart.strike_paise)
    case 'future': {
      const chosen = futures.toSorted((left, right) => (left.expiry ?? '').localeCompare(right.expiry ?? ''))[SLOTS.indexOf(chart.slot)]
      return source.kind === 'future' && chosen !== undefined && source.security.security_id === chosen.security_id
    }
    case 'condition':
      return false
  }
}

const PAISE_PER_RUPEE = 100

export function mtmSeries(book: LevelBook): DaySeries {
  const values = book.lines['book:mtm'] ?? []
  return { ts: book.seconds, value: book.seconds.map((_, at) => (values[at] == null ? null : values[at] / PAISE_PER_RUPEE)), strike: null }
}

export function paneLevelsOf(
  source: ChartSource,
  fills: readonly ReplayFill[],
  book: LevelBook,
  position: number,
  instruments: InstrumentsOf,
  futures: readonly Instrument[],
): PaneLevels {
  if (book.defs.length === 0) {
    return NO_LEVELS
  }
  const legs = legsOn(source, fills, instruments)
  const boxes =
    source.kind === 'strategy_mtm'
      ? bookBoxes(fills, book, position)
      : legBoxes(
          fills.filter((fill) => legs.has(fill.leg)),
          book,
          position,
        )
  const free = book.defs.filter((def) => isFree(def) && isOnChart(def.chart, source, legs, futures))
  return { boxes, free }
}
