import type { Instrument } from '../../api/types/replay'

const VIX_KEY = ':INDIAVIX'

export function fieldOf({ kind, key }: Instrument) {
  if (kind !== 'IDX') {
    return 'ltp'
  }
  return key.endsWith(VIX_KEY) ? 'vix' : 'spot_price'
}
