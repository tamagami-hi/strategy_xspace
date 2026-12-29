import { useEffect, useRef } from 'react'
import { useLiveStatus } from '../../api/queries/live'
import { useWhatIfOffer } from '../../api/queries/whatif'
import { replayStore, useKeptReplay } from '../../replay/replayStore'
import { LOST_GRACE_MS } from '../../replay/stream'
import { useLasting } from '../../replay/useLasting'
import type { WhatIfAddress } from '../../whatif/address'
import { whyShut } from '../../whatif/live/hours'
import { chosenIndex, dayToOpen, rowOf, snapshotOf, waitsUntil } from '../../whatif/live/liveDay'
import { UNREAD } from '../../whatif/live/liveWords'
import { useServerTime } from '../../whatif/live/useServerTime'
import { type WhatIf, wouldClose } from './useWhatIf'

export function useLiveDay(address: WhatIfAddress, { live, busy, follow }: Pick<WhatIf, 'live' | 'busy' | 'follow'>) {
  const { replay: kept } = useKeptReplay()
  const isAsked = address.data === 'live' || (address.underlying === undefined && live !== null)
  const read = useLiveStatus(isAsked)
  const status = read.data
  const now = useServerTime(status, read.dataUpdatedAt)
  const isUnread = read.isError && status === undefined
  const shut = status === undefined ? null : whyShut(status, now)
  const underlying = chosenIndex(status, address.underlying ?? live?.underlying ?? null)
  const date = dayToOpen(status, underlying)
  const isHeld = live?.whatIf !== undefined && live.underlying === underlying && (date === null || date === live.date)
  const mayRun = !isUnread && shut === null
  const isShown = isAsked && (mayRun || isHeld || date !== null)
  const offered = useWhatIfOffer(isShown && underlying !== '' ? underlying : null)
  const { refetch: readOffer } = offered
  const snapshot = snapshotOf(status, underlying)
  const isArchived = snapshot !== null && snapshot.archive !== null
  const minutes = rowOf(status, underlying)?.minutes ?? 0
  const until = waitsUntil(status, offered.data?.starts.first)
  const mayOpen = date !== null && (until === null || date !== status?.date)
  const hasRule = (offered.data?.rule ?? null) !== null
  const closes = wouldClose(kept, null)
  const isOver = live !== null && status !== undefined && live.live?.snapshot === false && (status.date !== live.date || status.state === 'closed')
  const isLost = useLasting(live?.live?.snapshot === false && kept?.view.lost === true, LOST_GRACE_MS)
  const tried = useRef<string | null>(null)
  const readBefore = useRef<number | null>(null)
  const open = () => (date === null ? undefined : void follow({ underlying, date }))

  useEffect(() => {
    if (isHeld || !isShown) {
      tried.current = null
      return
    }
    const wanted = `${date} ${underlying} ${minutes}`
    if (mayOpen && hasRule && closes === null && !busy && tried.current !== wanted) {
      tried.current = wanted
      open()
    }
  })
  useEffect(() => {
    if (!isLost) {
      readBefore.current = null
      return
    }
    readBefore.current ??= read.dataUpdatedAt
    if (!isOver && !busy && !read.isError && date === live?.date && read.dataUpdatedAt !== readBefore.current) {
      readBefore.current = read.dataUpdatedAt
      open()
    }
  })
  useEffect(() => {
    if (isArchived && isShown) {
      void readOffer({ cancelRefetch: false })
    }
  }, [isArchived, isShown, readOffer])
  useEffect(() => {
    if (isOver) {
      replayStore.end(live.id)
    }
  }, [isOver, live?.id])

  return {
    status,
    shut: isUnread ? UNREAD : shut,
    isShown,
    isRunning: isShown && mayRun,
    underlying,
    row: rowOf(status, underlying),
    snapshot,
    held: isHeld ? live : null,
    offered,
    closes: date === null ? null : closes,
    canOpen: mayOpen,
    waits: mayOpen ? null : until,
    open,
  }
}

export type LiveDay = ReturnType<typeof useLiveDay>
