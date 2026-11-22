import { useEffect, useRef } from 'react'
import styles from '../styles/components.module.css'
import { type Plotly, plotlyFor } from './plotlyBundles'

export interface Figure {
  data: unknown[]
  layout?: object
}

const CONFIG = { responsive: true, displaylogo: false }

function themed(layout: object | undefined) {
  const color = getComputedStyle(document.documentElement).getPropertyValue('--color-text').trim()
  return {
    paper_bgcolor: 'rgba(0,0,0,0)',
    plot_bgcolor: 'rgba(0,0,0,0)',
    font: { color },
    ...layout,
    autosize: true,
  }
}

export function PlotlyFigure({ label, figure }: { label: string; figure: Figure | undefined }) {
  const node = useRef<HTMLDivElement>(null)
  const drawer = useRef<Plotly | null>(null)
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
        void Plotly.react(target, figure.data, themed(figure.layout), CONFIG)
      })
    }
    return () => {
      left = true
    }
  }, [figure])
  return (
    <div ref={node} role="img" aria-label={label} aria-busy={figure === undefined || undefined} className={styles.figure} />
  )
}
