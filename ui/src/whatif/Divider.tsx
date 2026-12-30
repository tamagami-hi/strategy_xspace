import { type KeyboardEvent, type PointerEvent, type RefObject, useRef } from 'react'
import { rootFontPixels } from '../charts/figures'
import styles from '../styles/whatIfCharts.module.css'
import { FIRST_SHARE, heldShare } from './share'

export const SHARE_VARIABLE = '--big-share'

const STEP = 1
const LEAST = 0
const MOST = 100
const HINT = 'Drag it, or use the arrow keys; a double press brings the two halves back'

export function Divider({ share, box, onShare }: { share: number; box: RefObject<HTMLElement | null>; onShare: (share: number) => void }) {
  const dragged = useRef<number | null>(null)
  const held = (next: number) => {
    const width = (box.current?.getBoundingClientRect().width ?? 0) / rootFontPixels()
    return width > 0 ? heldShare(next, width) : next
  }
  const at = ({ clientX }: PointerEvent) => {
    const { left, width } = box.current?.getBoundingClientRect() ?? { left: 0, width: 0 }
    return held(((clientX - left) / width) * MOST)
  }
  const drag = (event: PointerEvent<HTMLDivElement>) => {
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      dragged.current = at(event)
      box.current?.style.setProperty(SHARE_VARIABLE, `${dragged.current}%`)
    }
  }
  const drop = () => {
    if (dragged.current !== null) {
      onShare(dragged.current)
      dragged.current = null
    }
  }
  const press = (event: KeyboardEvent) => {
    const now = held(share)
    const moves: Record<string, number> = { ArrowLeft: now - STEP, ArrowRight: now + STEP, Home: LEAST, End: MOST, Enter: FIRST_SHARE }
    if (event.key in moves) {
      event.preventDefault()
      onShare(held(moves[event.key]))
    }
  }
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="The line between the big charts and the column"
      aria-valuenow={Math.round(share)}
      aria-valuemin={LEAST}
      aria-valuemax={MOST}
      aria-valuetext={`${Math.round(share)} of 100 for the big charts`}
      title={HINT}
      tabIndex={0}
      className={styles.divider}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={drag}
      onPointerUp={drop}
      onPointerCancel={drop}
      onDoubleClick={() => onShare(FIRST_SHARE)}
      onKeyDown={press}
    />
  )
}
