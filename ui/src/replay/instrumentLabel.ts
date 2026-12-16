import type { Instrument } from '../api/types/replay'
import { instrumentName } from '../format/instrument'
import { strikeText } from '../format/strike'

const UNKNOWN_INSTRUMENT = 'an unknown instrument'

export function shortName(instrument: Instrument | null | undefined) {
  if (!instrument) {
    return instrument === null ? UNKNOWN_INSTRUMENT : ''
  }
  const { kind, underlying, strike_paise: strike, option_type: side } = instrument
  return (kind === 'OPT' || kind === 'SOPT') && strike !== null ? `${underlying ?? ''} ${strikeText(strike)} ${side ?? ''}`.trim() : instrumentName(instrument)
}
