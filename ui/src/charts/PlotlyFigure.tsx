import { useEffect, useRef } from 'react'
import styles from '../styles/components.module.css'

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

function plotly() {
  return import('plotly.js-dist-min').then((loaded) => loaded.default)
}

type Plotly = Awaited<ReturnType<typeof plotly>>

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
      void plotly().then((Plotly) => {
        if (!left) {
          drawer.current = Plotly
          void Plotly.react(target, figure.data, themed(figure.layout), CONFIG)
        }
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
