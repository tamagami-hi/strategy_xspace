import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import type { PictureAnswer, Trusted } from '../api/types/whatif'
import { useChartTheme } from '../charts/chartTheme'
import { ReadFailure } from '../components/ReadFailure'
import { paneWidth } from '../replay/charts/candleDay'
import type { PaneLook, Style } from '../replay/charts/layouts'
import { floorOf } from '../replay/charts/priceFloor'
import { type ChartSource, sourceKey } from '../replay/charts/source'
import { useDaySeries } from '../replay/charts/useDaySeries'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/whatIfCloud.module.css'
import { closestLines } from './charts/closest'
import { dayClock } from './charts/dayClock'
import { type NamedLevel, drawnLevels, realDay } from './charts/levels'
import { drawingOf, notesOf, switched, whyNotDrawn } from './charts/picture'
import { useDragged } from './charts/useDragged'
import { useReadout } from './charts/useReadout'
import { type SeenHolder, type WhatIfPane, createWhatIfPane } from './charts/whatIfPane'
import { lifted } from './lifted'
import { liveNote } from './live/liveDay'
import type { Switches } from './switches'

type Listener = (minute: number | null) => void

export interface ChartShown {
  session: ReplaySession
  source: ChartSource
  name: string
  look: Pick<PaneLook, 'width' | 'style'>
  position: number
}

export interface WhatIfChartProps {
  chart: ChartShown
  picture: PictureAnswer | null
  switches: Switches
  trusted?: Trusted
  levels?: readonly NamedLevel[]
  seen?: SeenHolder
  said?: ReactNode
  onPointer: Listener
  watchPointer: (listener: Listener) => () => void
}

type DrawnProps = WhatIfChartProps & { seen: SeenHolder; style: Style }

const NO_LEVELS: readonly NamedLevel[] = []

function usePaths({ chart, picture, switches, levels = NO_LEVELS, said = null }: DrawnProps, series: ReturnType<typeof useDaySeries>['data']) {
  const { session, source, look, position } = chart
  const { first_ts, last_ts, step_seconds: step = 1 } = session.grid
  const { cloud, outline, trace, closest: hasClosest, realDay: isRealShown } = switches
  const key = sourceKey(source)
  const width = paneWidth(look.width, step)
  const clock = useMemo(() => dayClock({ first_ts, last_ts }, width), [first_ts, last_ts, width])
  const drawing = useMemo(() => {
    const whole = picture && drawingOf(picture, source)
    return whole && switched(whole, switches)
  }, [picture, key, cloud, outline, trace])
  const from = isRealShown ? position : null
  const real = useMemo(() => (series === undefined || from === null ? null : realDay(series, from, clock)), [series, from, clock])
  const named = useMemo(() => drawnLevels(levels, source, picture?.minute_ts ?? null, clock), [levels, key, picture, clock])
  const closest = useMemo(() => (picture === null || !hasClosest ? [] : closestLines(picture, source)), [picture, key, hasClosest])
  const hasLongNote = said !== null
  const shown = useMemo(() => ({ drawing, real, levels: named, closest, hasLongNote }), [drawing, real, named, closest, hasLongNote])
  return { key, step, clock, shown }
}

function DrawnChart(props: DrawnProps) {
  const { chart, picture, trusted, seen, said = null, onPointer, watchPointer, style } = props
  const { session, source, name, position } = chart
  const box = useRef<HTMLDivElement>(null)
  const pane = useRef<WhatIfPane | null>(null)
  const isInside = useRef(false)
  const sent = useRef<number | null>(null)
  const [isWhole, setWhole] = useState(seen.current === null)
  const theme = useChartTheme()
  const readout = useReadout(pane)
  const dragged = useDragged(isWhole, () => setWhole(false))
  const day = useDaySeries(session, source)
  const { key, step, clock, shown } = usePaths(props, day.data)

  const send = useRef<Listener>(() => undefined)
  send.current = (minute) => {
    if (minute !== sent.current) {
      sent.current = minute
      onPointer(minute)
    }
  }

  useEffect(() => {
    if (box.current === null) {
      return undefined
    }
    const made = createWhatIfPane(box.current, style, theme, seen, (minute, path) => {
      if (isInside.current) {
        send.current(minute)
        lifted.put(path)
      }
    })
    pane.current = made
    const watching =
      typeof ResizeObserver === 'function'
        ? new ResizeObserver(([{ contentRect }]) => {
            made.sized(contentRect.width, contentRect.height)
            readout.write()
          })
        : null
    watching?.observe(box.current)
    return () => {
      watching?.disconnect()
      made.remove()
      pane.current = null
    }
  }, [])

  useEffect(() => pane.current?.setTheme(theme), [theme])
  useEffect(() => pane.current?.setFloor(floorOf(source)), [source.kind])
  useEffect(() => pane.current?.setClock(clock), [clock])
  useEffect(() => pane.current?.setWhole(isWhole), [isWhole])
  useEffect(() => {
    pane.current?.drawReal({ key, series: day.data, position, step })
    readout.write()
  }, [key, day.data, position, step, clock])
  useEffect(() => {
    pane.current?.drawPaths(shown)
    readout.write()
  }, [shown])
  useEffect(
    () =>
      watchPointer((minute) => {
        readout.minute.current = minute
        readout.write()
        if (!isInside.current) {
          pane.current?.pointAt(minute)
        }
      }),
    [watchPointer],
  )

  useEffect(() => {
    const lift = () => {
      pane.current?.lift(lifted.now())
      readout.write()
    }
    lift()
    return lifted.watch(lift)
  }, [])

  const refused = whyNotDrawn(picture, source)
  const live = refused === null && picture !== null ? liveNote(session) : null
  const notes = picture === null ? [] : notesOf(picture, source, trusted)
  const warned = refused === null ? said : null
  return (
    <div className={styles.chart}>
      <div
        ref={box}
        role="img"
        aria-label={name}
        tabIndex={0}
        className={styles.canvas}
        onPointerEnter={() => {
          isInside.current = true
        }}
        onPointerLeave={() => {
          isInside.current = false
          send.current(null)
          lifted.put(null)
        }}
        {...dragged}
      />
      <div className={styles.reading}>
        <p>
          <span ref={readout.when} className={styles.when} /> <span ref={readout.real} />
        </p>
        <p ref={readout.paths} />
        {refused !== null && <p className={styles.refused}>{refused}</p>}
      </div>
      {(live !== null || notes.length > 0 || warned !== null || !isWhole) && (
        <div className={styles.foot}>
          {live !== null && <p className={styles.live}>{live}</p>}
          {notes.map((note) => (
            <p key={note} className={styles.note}>
              {note}
            </p>
          ))}
          {warned}
          {!isWhole && (
            <button type="button" onClick={() => setWhole(true)}>
              Whole day
            </button>
          )}
        </div>
      )}
      <ReadFailure what="The chart" query={day} />
      {day.isPending && <p className={styles.waiting}>Reading the day…</p>}
    </div>
  )
}

export function WhatIfChart(props: WhatIfChartProps) {
  const own = useRef<SeenHolder['current']>(null)
  const { look, session } = props.chart
  const style = paneWidth(look.width, session.grid.step_seconds ?? 1) === 1 ? 'line' : look.style
  return <DrawnChart key={style} {...props} seen={props.seen ?? own} style={style} />
}
