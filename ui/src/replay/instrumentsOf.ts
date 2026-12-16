import type { Instrument } from '../api/types/replay'
import { parseKey } from '../format/key'

export type InstrumentsOf = ReadonlyMap<string, Instrument | null>

export function instrumentsOf(keys: readonly string[]): InstrumentsOf {
  return new Map(keys.map((key) => [key, parseKey(key)] as const))
}
