import type { Chain, ChainSide } from '../api/types/market'
import type { Draft, LegDraft } from '../builder/draft'
import { rupeesText } from '../builder/reading'
import { formatRupees } from '../format/rupees'
import { atmOf } from './atm'
import type { ChainPick } from './ChainTable'
import { causeOf } from './greeksUnknown'

export interface RuleChoice {
  text: string
  patch: Partial<LegDraft> | null
  why: string | null
}

function known(paise: number | null) {
  return paise !== null && paise > 0 ? paise : null
}

function premiumOf(cell: ChainSide, selection: Draft['selectionPrice']) {
  if (selection === 'ltp') {
    return known(cell.ltp_paise)
  }
  const bid = known(cell.bid_paise)
  const ask = known(cell.ask_paise)
  return bid === null || ask === null ? null : Math.round((bid + ask) / 2)
}

function stepsFromAtm(chain: Chain, strike: number) {
  const atm = atmOf(chain)
  if (atm.strike === null) {
    return { steps: null, why: atm.why }
  }
  const listed = chain.strikes.map((row) => row.strike_paise).sort((left, right) => left - right)
  return { steps: listed.indexOf(strike) - listed.indexOf(atm.strike), why: null }
}

function offsetText(steps: number) {
  return steps === 0 ? 'ATM' : `ATM ${steps > 0 ? '+' : '-'} ${Math.abs(steps)}`
}

function exactChoice(pick: ChainPick, pickedOn: string): RuleChoice {
  return {
    text: `The exact strike ${formatRupees(pick.strikePaise)}`,
    patch: { strike: 'chain', chainMode: 'exact', strikeRupees: rupeesText(pick.strikePaise), pickedOn },
    why: null,
  }
}

function offsetChoice(chain: Chain, pick: ChainPick, pickedOn: string): RuleChoice {
  const { steps, why } = stepsFromAtm(chain, pick.strikePaise)
  if (steps === null) {
    return { text: 'Its offset from ATM', patch: null, why }
  }
  return {
    text: `Its offset from ATM: ${offsetText(steps)}`,
    patch: { strike: 'chain', chainMode: 'offset', offset: String(steps), pickedOn },
    why: null,
  }
}

function premiumChoice(pick: ChainPick, selection: Draft['selectionPrice']): RuleChoice {
  const premium = premiumOf(pick.cell, selection)
  if (premium === null) {
    return { text: 'Its premium', patch: null, why: selection === 'ltp' ? 'no LTP at this second' : 'no bid and ask at this second' }
  }
  return {
    text: `Its premium: closest premium ${formatRupees(premium)}`,
    patch: { strike: 'closest_premium', premiumRupees: rupeesText(premium) },
    why: null,
  }
}

function unknownDeltaWhy(chain: Chain, cell: ChainSide) {
  const cause = causeOf(cell, chain.source === 'candles')
  const noRate = cell.greeks_unknown === 'no_risk_free_rate' || (cause === null && chain.risk_free_rate_ppb === null)
  if (noRate) {
    return 'no rate entered: the delta is unknown'
  }
  return cause ? `the delta is unknown at this second: ${cause.full}` : 'the delta is unknown at this second'
}

function deltaChoice(chain: Chain, pick: ChainPick): RuleChoice {
  const { delta } = pick.cell
  if (delta === null) {
    return { text: 'Its delta', patch: null, why: unknownDeltaWhy(chain, pick.cell) }
  }
  const target = Math.abs(delta).toFixed(2)
  return { text: `Its delta: closest delta ${target}`, patch: { strike: 'closest_delta', delta: target }, why: null }
}

export function ruleChoices(chain: Chain, pick: ChainPick, selection: Draft['selectionPrice'], pickedOn: string) {
  return [
    exactChoice(pick, pickedOn),
    offsetChoice(chain, pick, pickedOn),
    premiumChoice(pick, selection),
    deltaChoice(chain, pick),
  ]
}
