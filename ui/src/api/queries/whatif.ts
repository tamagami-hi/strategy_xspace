import { skipToken, useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { getJson } from '../client'
import type { ReplaySeriesReply } from '../../replay/charts/daySeries'
import type { KeptPicture, PictureAnswer, WhatIfAsked, WhatIfOffer, WhatIfSetting } from '../types/whatif'
import { useSend } from './admin'

const REPLAYS = '/api/v1/replays'
const MOST_AT_ONCE = 8

export function useWhatIfOffer(underlying: string | null) {
  return useQuery({
    queryKey: ['what-if', 'offer', underlying],
    queryFn:
      underlying === null
        ? skipToken
        : () => getJson<WhatIfOffer>(`/api/v1/what-if/offer?underlying=${encodeURIComponent(underlying)}`),
  })
}

export function usePutWhatIf() {
  return useSend<{ id: string; asked: WhatIfAsked }, WhatIfSetting>(
    'PUT',
    ({ id }) => `${REPLAYS}/${id}/what-if`,
    ({ asked }) => asked,
    [],
  )
}

export function useKeepPicture() {
  return useSend<{ id: string } & Pick<PictureAnswer, 'version' | 'minute_ts'>, KeptPicture>(
    'PUT',
    ({ id }) => `${REPLAYS}/${id}/what-if/kept`,
    ({ version }) => ({ version }),
    [],
  )
}

export function readAtTheMoney(id: string, of: 'atm_straddle' | 'atm_iv') {
  return getJson<ReplaySeriesReply>(`${REPLAYS}/${id}/what-if/real?of=${of}`)
}

function readPicture(id: string, keys: readonly string[]) {
  return getJson<PictureAnswer>(`${REPLAYS}/${id}/what-if/picture?of=${keys.join(',')}`)
}

function inParts(keys: readonly string[]) {
  return Array.from({ length: Math.ceil(keys.length / MOST_AT_ONCE) }, (_, at) => keys.slice(at * MOST_AT_ONCE, (at + 1) * MOST_AT_ONCE))
}

function joined(answers: readonly PictureAnswer[]): PictureAnswer | null {
  const [first] = answers
  return answers.every((each) => each.version === first.version) ? { ...first, charts: answers.flatMap((each) => each.charts) } : null
}

interface ShownPicture {
  wanted: string | null
  picture: PictureAnswer | null
}

const NOT_SHOWN: ShownPicture = { wanted: null, picture: null }

export function useWhatIfPicture(id: string, version: number | null, keys: readonly string[]) {
  const client = useQueryClient()
  const queryKey = ['what-if', id, 'picture']
  const wanted = version === null || keys.length === 0 ? null : `${version} ${keys.join(',')}`
  const latest = useRef({ wanted, keys })
  const tried = useRef<string | null>(null)
  const query = useQuery<ShownPicture>({
    queryKey,
    enabled: false,
    structuralSharing: false,
    queryFn: async () => {
      const asked = latest.current
      tried.current = asked.wanted
      const picture = joined(await Promise.all(inParts(asked.keys).map((part) => readPicture(id, part))))
      return picture === null ? (client.getQueryData<ShownPicture>(queryKey) ?? NOT_SHOWN) : { wanted: asked.wanted, picture }
    },
  })
  const { refetch, isFetching, data } = query
  useEffect(() => {
    latest.current = { wanted, keys }
    if (wanted !== null && !isFetching && tried.current !== wanted && data?.wanted !== wanted) {
      void refetch()
    }
  })
  return { picture: data?.picture ?? null, query, retry: () => void refetch() }
}
