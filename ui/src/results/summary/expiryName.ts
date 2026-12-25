import type { DteBasis } from '../../api/types'
import { UNKNOWN } from '../../format/unknown'

export function expiryName(key: string, basis: DteBasis | undefined) {
  if (key === '0') {
    return 'Expiry day'
  }
  if (key === '1') {
    return 'Day before expiry'
  }
  return key === UNKNOWN ? 'Days to expiry unknown' : `${key} ${basis === 'session' ? 'sessions' : 'days'} before expiry`
}
