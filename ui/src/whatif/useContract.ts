import type { WhatIfSetting } from '../api/types/whatif'
import { useKept } from '../pages/shell/kept'
import { sourceName } from '../replay/charts/source'

export const STRADDLE = 'atm_straddle'
const OPTION = /^(ce|pe):(\d+)$/

export function contractName(contract: string, underlying: string) {
  const [, side, strike] = OPTION.exec(contract) ?? []
  const source = side === undefined ? ({ kind: STRADDLE } as const) : { kind: side === 'ce' ? ('ce' as const) : ('pe' as const), strike: Number(strike) }
  return sourceName(source, underlying)
}

export function strikeOf(contract: string, { strikes }: Pick<WhatIfSetting, 'strikes'>) {
  const [, , strike] = OPTION.exec(contract) ?? []
  return strike === undefined ? strikes.at_the_money_paise : Number(strike)
}

export function offeredContracts({ strikes }: Pick<WhatIfSetting, 'strikes'>, shown: readonly string[]) {
  const atm = strikes.at_the_money_paise
  const atTheMoney = atm === null ? [] : [`ce:${atm}`, `pe:${atm}`]
  return [...new Set([STRADDLE, ...atTheMoney, ...shown.filter((key) => OPTION.test(key))])]
}

export function useContract(setting: Pick<WhatIfSetting, 'strikes'>, shown: readonly string[]) {
  const [kept, choose] = useKept('whatif:contract', STRADDLE)
  const offered = offeredContracts(setting, shown)
  return { contract: offered.includes(kept) ? kept : STRADDLE, offered, choose }
}
