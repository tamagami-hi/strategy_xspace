import { useEffect, useRef, useState } from 'react'
import { readReplayChain } from '../api/queries/replay'
import type { Chain } from '../api/types/market'

const CHAIN_GAP_MS = 1000
const NOT_FETCHED = { version: null, at: Number.NEGATIVE_INFINITY }

export function useChainFeed(replay: string, open: boolean, version: number | null, ts: number) {
  const [chain, setChain] = useState<Chain | null>(null)
  const [problem, setProblem] = useState<Error | null>(null)
  const second = useRef(ts)
  const fetched = useRef<{ version: number | null; at: number }>(NOT_FETCHED)
  const asked = useRef(0)
  const shown = useRef(0)
  useEffect(() => {
    second.current = ts
  })
  useEffect(() => {
    shown.current = asked.current
    fetched.current = NOT_FETCHED
    setChain(null)
    setProblem(null)
  }, [replay])
  useEffect(() => {
    if (!open || version === null || version === fetched.current.version) {
      return undefined
    }
    const timer = setTimeout(
      () => {
        fetched.current = { version, at: Date.now() }
        asked.current += 1
        const order = asked.current
        const answered = (show: () => void) => {
          if (order > shown.current) {
            shown.current = order
            show()
          }
        }
        readReplayChain(replay, second.current).then(
          (read) =>
            answered(() => {
              setChain(read)
              setProblem(null)
            }),
          (error: Error) => answered(() => setProblem(error)),
        )
      },
      Math.max(0, fetched.current.at + CHAIN_GAP_MS - Date.now()),
    )
    return () => clearTimeout(timer)
  }, [open, replay, version])
  return { chain, problem }
}
