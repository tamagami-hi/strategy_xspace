import { type RefObject, useEffect, useReducer, useRef, useState } from 'react'
import { rootFontPixels } from '../../charts/figures'
import styles from '../../styles/replayMeasure.module.css'
import { type Anchor, measureLines, measured } from './measure'
import type { PaneChart, Placed } from './paneChart'

interface Span {
  from: Anchor
  to: Anchor
}

interface MeasureProps {
  frame: RefObject<HTMLDivElement | null>
  canvas: RefObject<HTMLDivElement | null>
  chart: RefObject<PaneChart | null>
  drawn: string
  width: number
  pnl: boolean
  armed: boolean
  onUsed: () => void
}

function pointIn(canvas: HTMLElement, event: PointerEvent): Placed {
  const box = canvas.getBoundingClientRect()
  return { x: event.clientX - box.left, y: event.clientY - box.top }
}

function rem(pixels: number, root: number) {
  return `${pixels / root}rem`
}

function Drawn({ span, chart, width, pnl }: { span: Span; chart: PaneChart; width: number; pnl: boolean }) {
  const from = chart.placeOf(span.from)
  const to = chart.placeOf(span.to)
  if (from === null || to === null) {
    return null
  }
  const root = rootFontPixels()
  const between = measured(span.from, span.to, width, pnl)
  const [moved, across] = measureLines(between)
  const box = {
    left: rem(Math.min(from.x, to.x), root),
    top: rem(Math.min(from.y, to.y), root),
    width: rem(Math.abs(to.x - from.x), root),
    height: rem(Math.abs(to.y - from.y), root),
  }
  return (
    <>
      <div className={styles.box} data-rising={between.rising} style={box} />
      <div
        role="status"
        aria-label="Measured"
        className={styles.label}
        data-rising={between.rising}
        data-below={to.y >= from.y}
        style={{ left: rem(to.x, root), top: rem(to.y, root) }}
      >
        <div>{moved}</div>
        <div>{across}</div>
      </div>
    </>
  )
}

export function Measure({ frame, canvas, chart, drawn, width, pnl, armed, onUsed }: MeasureProps) {
  const [span, setSpan] = useState<Span | null>(null)
  const [, redraw] = useReducer((count: number) => count + 1, 0)
  const held = useRef({ armed, onUsed, dragging: false })
  held.current = { ...held.current, armed, onUsed }

  useEffect(() => setSpan(null), [drawn])

  const shown = span !== null
  useEffect(() => (shown ? chart.current?.onRange(redraw) : undefined), [shown, chart, drawn])

  useEffect(() => {
    const area = frame.current
    if (!area) {
      return undefined
    }
    const anchorOf = (event: PointerEvent) => {
      const made = chart.current
      const box = canvas.current
      if (!made || !box) {
        return null
      }
      const { x, y } = pointIn(box, event)
      return made.anchorAt(x, y)
    }
    const down = (event: PointerEvent) => {
      if (!(held.current.armed || event.shiftKey)) {
        setSpan(null)
        return
      }
      const anchor = anchorOf(event)
      if (anchor === null) {
        return
      }
      event.preventDefault()
      event.stopPropagation()
      area.setPointerCapture?.(event.pointerId)
      chart.current?.holdStill(true)
      held.current.dragging = true
      setSpan({ from: anchor, to: anchor })
    }
    const move = (event: PointerEvent) => {
      if (!held.current.dragging) {
        return
      }
      event.stopPropagation()
      const anchor = anchorOf(event)
      if (anchor !== null) {
        setSpan((before) => (before === null ? null : { ...before, to: anchor }))
      }
    }
    const up = (event: PointerEvent) => {
      if (!held.current.dragging) {
        return
      }
      held.current.dragging = false
      area.releasePointerCapture?.(event.pointerId)
      chart.current?.holdStill(false)
      held.current.onUsed()
    }
    const key = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) {
        return
      }
      setSpan(null)
      if (held.current.armed) {
        held.current.onUsed()
      }
    }
    area.addEventListener('pointerdown', down, true)
    area.addEventListener('pointermove', move, true)
    area.addEventListener('pointerup', up, true)
    area.addEventListener('pointercancel', up, true)
    window.addEventListener('keydown', key)
    return () => {
      area.removeEventListener('pointerdown', down, true)
      area.removeEventListener('pointermove', move, true)
      area.removeEventListener('pointerup', up, true)
      area.removeEventListener('pointercancel', up, true)
      window.removeEventListener('keydown', key)
    }
  }, [frame, canvas, chart])

  const made = chart.current
  return (
    <div className={styles.layer} data-armed={armed}>
      {span && made && <Drawn span={span} chart={made} width={width} pnl={pnl} />}
    </div>
  )
}
