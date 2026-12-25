import { useEffect, useRef } from 'react'
import styles from '../styles/components.module.css'
import { useChartTheme } from './chartTheme'
import { daysInOrder } from './dateAxis'
import { type Plotly, plotlyFor } from './plotlyBundles'
import { figureNote, themedData, themedLayout } from './plotlyTheme'

export interface Figure {
  data: unknown[]
  layout?: object
}

const CONFIG = { responsive: true, displaylogo: false }

export function PlotlyFigure({ label, figure }: { label: string; figure: Figure | undefined }) {
  const node = useRef<HTMLDivElement>(null)
  const drawer = useRef<Plotly | null>(null)
  const theme = useChartTheme()
  useEffect(() => {
    const target = node.current
    return () => {
      if (target) {
        drawer.current?.purge(target)
      }
    }
  }, [])
  useEffect(() => {
    const target = node.current
    let left = false
    if (target && figure) {
      void plotlyFor(figure.data).then((Plotly) => {
        if (left) {
          return
        }
        if (drawer.current && drawer.current !== Plotly) {
          drawer.current.purge(target)
        }
        drawer.current = Plotly
        void Plotly.react(target, themedData(figure.data, theme), themedLayout(daysInOrder(figure.layout, figure.data), theme), CONFIG)
      })
    }
    return () => {
      left = true
    }
  }, [figure, theme])
  const note = figureNote(figure?.layout)
  return (
    <>
      <div ref={node} role="img" aria-label={label} aria-busy={figure === undefined || undefined} className={styles.figure} />
      {note !== null && <p className={styles.figureNote}>{note}</p>}
    </>
  )
}
