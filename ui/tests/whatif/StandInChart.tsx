import { useEffect, useRef } from 'react'
import type { WhatIfChartProps } from '../../src/whatif/WhatIfChart'

export const POINTED = Date.UTC(2021, 1, 1, 4, 30)
export const drawn = { times: 0 }

export function WhatIfChart({ chart: { name, position }, picture, said, laid = [], onPointer, watchPointer }: WhatIfChartProps) {
  const read = useRef<HTMLSpanElement>(null)
  drawn.times += 1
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
    <div role="img" aria-label={`Drawn: ${name}`} data-picture={picture?.version ?? 'none'} data-position={position}>
      <button type="button" onClick={() => onPointer(POINTED)}>
        Point on {name}
      </button>
      <button type="button" onClick={() => onPointer(null)}>
        Leave {name}
      </button>
      <span ref={read} data-testid="pointed" />
      {said}
      {laid.map((words) => (
        <p key={words}>{words}</p>
      ))}
    </div>
  )
}
