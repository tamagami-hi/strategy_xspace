import type { ShareAnswer } from '../api/types/whatifShare'
import { useKept } from '../pages/shell/kept'
import { useAnswer } from './useAnswer'

export interface ShareMove {
  of: string
  percent: number
}

function sharePath(replay: string, version: number, move: ShareMove | null) {
  const asked = move === null ? '' : `of=${encodeURIComponent(move.of)}&percent=${move.percent}&`
  return `/api/v1/replays/${replay}/what-if/share?${asked}version=${version}`
}

export function useShareMove(replay: string) {
  return useKept<ShareMove | null>(`whatif:${replay}:share`, null)
}

export function useMovers(replay: string, version: number | null, isOffered: boolean) {
  return useAnswer<ShareAnswer>(version === null || !isOffered ? null : { path: sharePath(replay, version, null), subject: `${replay} movers` })
}

export function useShareHour(replay: string, version: number | null, move: ShareMove | null) {
  const asked = version === null || move === null ? null : { path: sharePath(replay, version, move), subject: `${replay} ${move.of} ${move.percent}` }
  const answer = useAnswer<ShareAnswer>(asked)
  return { ...answer, data: answer.data?.version === version ? answer.data : undefined }
}
