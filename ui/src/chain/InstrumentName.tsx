import { instrumentName } from '../format/instrument'
import { parseKey } from '../format/key'

const UNKNOWN_INSTRUMENT = 'an unknown instrument'

export function InstrumentName({ instrumentKey }: { instrumentKey: string | null }) {
  if (instrumentKey === null) {
    return null
  }
  const instrument = parseKey(instrumentKey)
  return instrument === null ? UNKNOWN_INSTRUMENT : instrumentName(instrument)
}
