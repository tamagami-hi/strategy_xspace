import type { Instrument } from '../api/types/replay'
import { strikeText } from './strike'

export type Named = Pick<Instrument, 'kind' | 'underlying' | 'expiry' | 'strike_paise' | 'option_type'>

export function instrumentName({ kind, underlying, expiry, strike_paise: strike, option_type: side }: Named) {
  const name = underlying ?? 'an instrument'
  if (kind === 'OPT' || kind === 'SOPT') {
    return [name, strike === null ? null : strikeText(strike), side, expiry].filter((part) => part !== null).join(' ')
  }
  if (kind === 'FUT' || kind === 'SFUT') {
    return `${name} future${expiry === null ? '' : ` ${expiry}`}`
  }
  return kind === 'EQ' ? `${name} shares` : `${name} spot`
}
