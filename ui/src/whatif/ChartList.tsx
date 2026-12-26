import { type ReactNode, useEffect, useRef } from 'react'
import { PlusIcon } from '../components/icons'
import styles from '../styles/whatIfCharts.module.css'
import { ChartCard, type ChartDay, type ShownChart, type Way } from './ChartCard'
import type { ChartListState } from './useChartList'
import type { Nearby } from './useNearby'

const BY: Record<Way, number> = { up: -1, down: 1 }

interface Goal {
  place: string | null
  does?: Way | 'remove'
}

function find(root: HTMLElement | null, { place, does }: Goal) {
  if (place === null) {
    return root?.querySelector<HTMLElement>('[data-does="add"]')
  }
  const card = root?.querySelector<HTMLElement>(`[data-place="${place}"]`)
  return does === undefined ? card : card?.querySelector<HTMLElement>(`[data-does="${does}"]`)
}

export function ChartList({
  list,
  day,
  near,
  watch,
  draw,
}: {
  list: ChartListState
  day: ChartDay
  near: Nearby['near']
  watch: Nearby['watch']
  draw: (shown: ShownChart) => ReactNode
}) {
  const root = useRef<HTMLDivElement>(null)
  const goal = useRef<Goal | null>(null)
  const { charts } = list
  useEffect(() => {
    if (goal.current !== null) {
      find(root.current, goal.current)?.focus()
      goal.current = null
    }
  }, [charts])
  const remove = (id: string, at: number) => {
    const next = charts[at + 1] ?? charts[at - 1]
    goal.current = next === undefined ? { place: null } : { place: next.id, does: 'remove' }
    list.remove(id)
  }
  return (
    <div ref={root} className={styles.list}>
      {charts.map((chart, at) => (
        <ChartCard
          key={chart.id}
          {...{ chart, at, day, watch, draw }}
          of={charts.length}
          near={near.has(chart.id)}
          onContent={(content) => list.show(chart.id, content)}
          onLook={(look) => list.look(chart.id, look)}
          onMove={(way) => {
            goal.current = { place: chart.id, does: way }
            list.move(chart.id, BY[way])
          }}
          onRemove={() => remove(chart.id, at)}
        />
      ))}
      {charts.length === 0 && <p className={styles.none}>No chart is on the page. Add one to see a premium or a volatility along the paths.</p>}
      <button
        type="button"
        data-does="add"
        className={styles.add}
        onClick={() => {
          goal.current = { place: list.add() }
        }}
      >
        <PlusIcon />
        Add a chart
      </button>
    </div>
  )
}
