import { useEffect, useRef, useState } from 'react'
import { readReplayChain } from '../api/queries/replay'
import type { Chain } from '../api/types/market'

const CHAIN_GAP_MS = 1000

export function useChainFeed(replay: string, open: boolean, version: number | null, ts: number) {
  const [chain, setChain] = useState<Chain | null>(null)
  const [problem, setProblem] = useState<Error | null>(null)
  const second = useRef(ts)
  const fetched = useRef<{ version: number | null; at: number }>({ version: null, at: Number.NEGATIVE_INFINITY })
  useEffect(() => {
    second.current = ts
  })
  useEffect(() => {
    if (!open || version === null || version === fetched.current.version) {
      return undefined
    }
    const timer = setTimeout(
      () => {
        fetched.current = { version, at: Date.now() }
        readReplayChain(replay, second.current).then((read) => {
          setChain(read)
          setProblem(null)
        }, setProblem)
      },
      Math.max(0, fetched.current.at + CHAIN_GAP_MS - Date.now()),
    )
    return () => clearTimeout(timer)
  }, [open, replay, version])
  return { chain, problem }
}
