import type { Range } from '../../api/queries/strategies'
import type { Catalogue, StockSplit } from '../../api/types'
import type { SetupSpec, SetupVersion } from '../../api/types/runs'
import { kindText, ratioText, splitText } from '../../format/splits'
import { underlyingOf } from './setup'

export type SplitVersion = Pick<SetupVersion, 'spec' | 'reads_derivatives'>

function splitsOf(catalogue: Catalogue | undefined, spec: SetupSpec) {
  const { kind, name } = underlyingOf(spec)
  return catalogue?.underlyings.find((each) => each.kind === kind && each.name === name)?.splits ?? []
}

const OTHERS = 'A few other days can be left out too, where the prices do not show their scale; the result names each.'

function putBack(splits: StockSplit[], symbol: string) {
  const named = splits.map((split) => `its ${splitText(split)}`).join(' and ')
  const months = splits.length === 1 ? 'the contract month it falls in' : 'the contract months they fall in'
  return `Before ${named}, ${symbol}'s share prices on minute candles are put back as they traded; the days of ${months} are left out until then. ${OTHERS}`
}

const WATCHED_DAYS = 20
const DAY_MS = 86_400_000

function startsWatched(split: StockSplit, range: Range) {
  const past = (Date.parse(range.from) - Date.parse(split.first_day)) / DAY_MS
  return split.confirmed && past >= 0 && past <= WATCHED_DAYS
}

function watched(split: StockSplit) {
  return `In the first ten sessions from its ${splitText(split)}, ${split.symbol}'s share on minute candles is checked against its future; a day that still stands on the old prices, or on no known scale, is left out and the result names it.`
}

function leftPosition(split: StockSplit) {
  return `A position held over the ${ratioText(split)} of ${split.symbol} on ${split.first_day} is left out of every figure.`
}

function proposed(split: StockSplit) {
  return `A ${kindText(split)} of ${split.symbol} on ${split.first_day} is proposed and not confirmed, so nothing is left out for it yet.`
}

export function splitNotes(catalogue: Catalogue | undefined, version: SplitVersion | undefined, range: Range | null) {
  if (version === undefined || range === null) {
    return []
  }
  const { spec, reads_derivatives } = version
  const splits = splitsOf(catalogue, spec)
  const ahead = splits.filter((split) => range.from < split.first_day)
  const confirmed = ahead.filter((split) => split.confirmed)
  const waiting = ahead.filter((split) => !split.confirmed).map(proposed)
  const derivatives = reads_derivatives === true || spec.legs.some((leg) => leg.instrument.type !== 'equity')
  if (derivatives) {
    const begun = splits.filter((split) => startsWatched(split, range)).map(watched)
    return [...(confirmed.length === 0 ? [] : [putBack(confirmed, confirmed[0].symbol)]), ...begun, ...waiting]
  }
  const crossed = confirmed.filter((split) => split.first_day <= range.to)
  return [...(spec.strategy_type.type === 'intraday' ? [] : crossed.map(leftPosition)), ...waiting]
}
