import type { Range } from '../../api/queries/strategies'
import type { Catalogue, StockSplit } from '../../api/types'
import type { SetupSpec, SetupVersion } from '../../api/types/runs'
import { kindText, ratioText } from '../../format/splits'
import { underlyingOf } from './setup'

const TWO_SCALES = 'its shares, futures and options are on two price scales'

export type SplitVersion = Pick<SetupVersion, 'spec' | 'reads_derivatives'>

function splitsOf(catalogue: Catalogue | undefined, spec: SetupSpec) {
  const { kind, name } = underlyingOf(spec)
  return catalogue?.underlyings.find((each) => each.kind === kind && each.name === name)?.splits ?? []
}

function leftDays(split: StockSplit, range: Range) {
  const whole = range.to < split.first_day
  const days = whole ? 'No day of this range is run' : `The days before ${split.first_day} are left out`
  return `${days}: before the ${ratioText(split)} of ${split.symbol} on ${split.first_day}, ${TWO_SCALES}.`
}

function leftPosition(split: StockSplit) {
  return `A position held over the ${ratioText(split)} of ${split.symbol} on ${split.first_day} is left out of every figure.`
}

function proposed(split: StockSplit) {
  return `A ${kindText(split.kind)} of ${split.symbol} on ${split.first_day} is proposed and not confirmed, so nothing is left out for it yet.`
}

export function splitNotes(catalogue: Catalogue | undefined, version: SplitVersion | undefined, range: Range | null) {
  if (version === undefined || range === null) {
    return []
  }
  const { spec, reads_derivatives } = version
  const ahead = splitsOf(catalogue, spec).filter((split) => range.from < split.first_day)
  const confirmed = ahead.filter((split) => split.confirmed)
  const waiting = ahead.filter((split) => !split.confirmed).map(proposed)
  const derivatives = reads_derivatives === true || spec.legs.some((leg) => leg.instrument.type !== 'equity')
  if (derivatives) {
    return [...confirmed.slice(-1).map((split) => leftDays(split, range)), ...waiting]
  }
  const crossed = confirmed.filter((split) => split.first_day <= range.to)
  return [...(spec.strategy_type.type === 'intraday' ? [] : crossed.map(leftPosition)), ...waiting]
}
