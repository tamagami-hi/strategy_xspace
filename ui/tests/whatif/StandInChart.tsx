import { useEffect, useRef } from 'react'
import type { PointerListener } from '../../src/whatif/pointer'

export interface StandInProps {
  name: string
  points: number
  onPointer: (minute: number | null) => void
  watchPointer: (listener: PointerListener) => () => void
}

export function StandInChart({ name, points, onPointer, watchPointer }: StandInProps) {
  const read = useRef<HTMLSpanElement>(null)
  useEffect(
    () =>
      watchPointer((minute) => {
        if (read.current) {
          read.current.textContent = minute === null ? 'nowhere' : String(minute)
        }
      }),
    [watchPointer],
  )
  return (
    <div role="img" aria-label={`Drawn: ${name}`}>
      <button type="button" onClick={() => onPointer(points)}>
        Point on {name}
      </button>
      <button type="button" onClick={() => onPointer(null)}>
        Leave {name}
      </button>
      <span ref={read} data-testid="pointed" />
    </div>
  )
}
