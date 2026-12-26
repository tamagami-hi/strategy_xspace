import type { ReadingAnswer, WhatIfLineName } from '../api/types/whatif'
import { useAnswer } from './useAnswer'

export interface ReadingAsked {
  replay: string
  version: number
  line: WhatIfLineName
  ts: number
  contract: string
}

function readingPath({ replay, version, line, ts, contract }: ReadingAsked) {
  return `/api/v1/replays/${replay}/what-if/reading?line=${line}&ts=${ts}&contract=${encodeURIComponent(contract)}&version=${version}`
}

export function useReading(asked: ReadingAsked | null, isSeen = true) {
  return useAnswer<ReadingAnswer>(asked && { path: readingPath(asked), subject: `${asked.replay} ${asked.line} ${asked.contract}` }, isSeen)
}
