import { type UseQueryResult, useQueries } from '@tanstack/react-query'
import { useCallback } from 'react'
import { instrumentQuery } from '../api/queries/replay'
import type { Instrument } from '../api/types/replay'

export type InstrumentsOf = ReadonlyMap<number, Instrument | null>

export function useInstrumentsOf(ids: readonly number[]): InstrumentsOf {
  const combine = useCallback(
    (found: UseQueryResult<Instrument>[]): InstrumentsOf =>
      new Map(
        found.flatMap(({ data, isError }, at) => {
          const known = data ?? (isError ? null : undefined)
          return known === undefined ? [] : [[ids[at], known] as const]
        }),
      ),
    [ids],
  )
  return useQueries({ queries: ids.map(instrumentQuery), combine })
}
