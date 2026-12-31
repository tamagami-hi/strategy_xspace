import type { WhatIfSetting } from '../api/types/whatif'
import { useKept } from '../pages/shell/kept'
import { sourceName } from '../replay/charts/source'
import type { ReplaySession } from '../replay/useReplaySession'
import type { Side } from './sides'

export interface Chosen {
  side: Side
  strike: number | null
}

export const STRADDLE = 'atm_straddle'
const OPTION = /^(ce|pe):(\d+)$/
const AT_A_STRIKE = /^(?:straddle|ce|pe):(\d+)$/
const FIRST: Chosen = { side: 'straddle', strike: null }
const NO_STRIKES: readonly number[] = []

export function isStraddle(contract: string) {
  return contract === STRADDLE || contract.startsWith('straddle:')
}

export function contractName(contract: string, underlying: string) {
  const [, side, strike] = OPTION.exec(contract) ?? []
  const source = side === undefined ? ({ kind: STRADDLE } as const) : { kind: side === 'ce' ? ('ce' as const) : ('pe' as const), strike: Number(strike) }
  return sourceName(source, underlying)
}

export function strikeOf(contract: string, { strikes }: Pick<WhatIfSetting, 'strikes'>) {
  const [, strike] = AT_A_STRIKE.exec(contract) ?? []
  return strike === undefined ? strikes.at_the_money_paise : Number(strike)
}

export function offeredContracts({ strikes }: Pick<WhatIfSetting, 'strikes'>, shown: readonly string[]) {
  const atm = strikes.at_the_money_paise
  const atTheMoney = atm === null ? [] : [`ce:${atm}`, `pe:${atm}`]
  return [...new Set([STRADDLE, ...atTheMoney, ...shown.filter((key) => OPTION.test(key))])]
}

export function useContract({ chain }: Pick<ReplaySession, 'chain'>, setting: Pick<WhatIfSetting, 'strikes'>) {
  const [kept, onChosen] = useKept<Chosen>('whatif:option', FIRST)
  const strikes = chain?.strikes ?? NO_STRIKES
  const strike = kept.strike !== null && strikes.includes(kept.strike) ? kept.strike : null
  const held = strike ?? setting.strikes.at_the_money_paise
  const side = held === null ? FIRST.side : kept.side
  const contract = strike === null && side === FIRST.side ? STRADDLE : `${side}:${held}`
  return { contract, choice: { chosen: { side, strike }, held, strikes, onChosen } }
}
