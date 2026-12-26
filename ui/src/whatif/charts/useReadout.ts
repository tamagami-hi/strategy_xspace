import { type RefObject, useRef } from 'react'
import type { WhatIfPane } from './whatIfPane'

export function useReadout(pane: RefObject<WhatIfPane | null>) {
  const when = useRef<HTMLSpanElement>(null)
  const real = useRef<HTMLSpanElement>(null)
  const paths = useRef<HTMLParagraphElement>(null)
  const minute = useRef<number | null>(null)
  const write = () => {
    const told = pane.current?.told(minute.current)
    if (told === undefined) {
      return
    }
    for (const [slot, text] of [[when, told.when], [real, told.real], [paths, told.paths]] as const) {
      if (slot.current !== null && slot.current.textContent !== text) {
        slot.current.textContent = text
      }
    }
  }
  return { when, real, paths, minute, write }
}
