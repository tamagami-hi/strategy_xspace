import { type RefObject, useState } from 'react'
import { Notice, useFading } from './Afloat'

const REFUSED = 'The browser did not allow full screen'

export function useFullScreenRefusal() {
  const [refusals, setRefusals] = useState(0)
  useFading(refusals === 0 ? null : refusals, () => setRefusals(0))
  return {
    isRefused: refusals > 0,
    onRefused: (refused: boolean) => setRefusals((held) => (refused ? held + 1 : 0)),
    dismiss: () => setRefusals(0),
  }
}

export type FullScreenRefusal = ReturnType<typeof useFullScreenRefusal>

export function RefusedNotice({ refusal, after }: { refusal: FullScreenRefusal; after: RefObject<HTMLElement | null> }) {
  return refusal.isRefused ? <Notice name="the refusal" text={REFUSED} after={after} onDismiss={refusal.dismiss} /> : null
}

const NAME = 'Full screen'
const SIGN = '⛶'

export function FullScreen({ of, onRefused, isSmall = false }: { of: RefObject<HTMLElement | null>; onRefused: (refused: boolean) => void; isSmall?: boolean }) {
  if (!document.fullscreenEnabled) {
    return null
  }
  const toggle = () => {
    const asked = document.fullscreenElement ? document.exitFullscreen() : of.current?.requestFullscreen()
    asked?.then(
      () => onRefused(false),
      () => onRefused(true),
    )
  }
  return (
    <button type="button" onClick={toggle} aria-label={NAME} title={NAME}>
      {isSmall ? SIGN : NAME}
    </button>
  )
}
