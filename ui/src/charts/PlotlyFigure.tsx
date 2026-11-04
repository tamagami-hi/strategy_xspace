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

export function PlotlyFigure({ label, figure }: { label: string; figure: Figure }) {
  const node = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const target = node.current
    let left = false
    let purge: (() => void) | null = null
    void import('plotly.js-dist-min').then(({ default: Plotly }) => {
      if (left || !target) {
        return
      }
      void Plotly.react(target, figure.data, themed(figure.layout), CONFIG)
      purge = () => Plotly.purge(target)
    })
    return () => {
      left = true
      purge?.()
    }
  }, [figure])
  return <div ref={node} role="img" aria-label={label} className={styles.figure} />
}
