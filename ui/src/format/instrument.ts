import type { Instrument } from '../api/types/replay'
import { formatRupees } from './rupees'

export type Named = Pick<Instrument, 'kind' | 'underlying' | 'expiry' | 'strike_paise' | 'option_type'>

export function instrumentName({ kind, underlying, expiry, strike_paise: strike, option_type: side }: Named) {
  const name = underlying ?? 'an instrument'
  if (kind === 'OPT') {
    return [name, strike === null ? null : formatRupees(strike), side, expiry].filter((part) => part !== null).join(' ')
  }
  if (kind === 'FUT') {
    return `${name} future${expiry === null ? '' : ` ${expiry}`}`
  }
  return kind === 'EQ' ? `${name} shares` : `${name} spot`
}
