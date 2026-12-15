import type { DteBasis } from '../api/types'

export function dteHeader(basis: DteBasis | undefined) {
  return basis === 'session' ? 'Session DTE' : 'DTE'
}

export function dteRem(basis: DteBasis | undefined) {
  return basis === 'session' ? 7 : 4
}
