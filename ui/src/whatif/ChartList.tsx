import type { ReactNode } from 'react'
import { PlusIcon } from '../components/icons'
import styles from '../styles/whatIfCharts.module.css'
import { ChartCard, type ShownChart } from './ChartCard'
import type { ChartDay } from './ChartChoices'
import { contentName } from './contents'
import { isSpot } from './remembered'
import type { ChartsState } from './useCharts'
import type { Goal } from './useGoal'
import type { Nearby } from './useNearby'

export interface ChartsProps {
  list: ChartsState
  day: ChartDay
  onGoal: (goal: Goal) => void
  draw: (shown: ShownChart) => ReactNode
}

function AddChart({ list, onGoal, className }: Pick<ChartsProps, 'list' | 'onGoal'> & { className: string }) {
  return (
    <button type="button" data-does="add" className={className} onClick={() => onGoal({ place: list.add() })}>
      <PlusIcon />
      Add a chart
    </button>
  )
}

function removal({ list, onGoal }: Pick<ChartsProps, 'list' | 'onGoal'>, id: string) {
  const { charts } = list
  const at = charts.findIndex((each) => each.id === id)
  const next = charts[at + 1] ?? charts[at - 1]
  return () => {
    onGoal(next === undefined || isSpot(next) ? { place: null } : { place: next.id, does: 'remove' })
    list.remove(id)
  }
}

export function BigCharts({ list, day, onGoal, onPointed, draw }: ChartsProps & { onPointed: (id: string) => void }) {
  const { charts, big, layout } = list
  const shown = charts.slice(0, big)
  return (
    <div className={styles.big} data-layout={layout}>
      {shown.map((chart, at) => (
        <ChartCard
          key={chart.id}
          big
          near
          {...{ chart, at, day, draw }}
          of={charts.length}
          onPointed={() => onPointed(chart.id)}
          onContent={(content) => list.show(chart.id, content)}
          onLook={(look) => list.look(chart.id, look)}
          onRemove={removal({ list, onGoal }, chart.id)}
        />
      ))}
      {Array.from({ length: big - shown.length }, (_, at) => (
        <div key={at} className={styles.empty}>
          <AddChart list={list} onGoal={onGoal} className={styles.add} />
        </div>
      ))}
    </div>
  )
}

export function ChartList({
  list,
  day,
  near,
  watch,
  target,
  onGoal,
  draw,
}: ChartsProps & { near: Nearby['near']; watch: Nearby['watch']; target: string | null }) {
  const { charts, big } = list
  const large = charts.slice(0, big)
  const other = large.find((each) => each.id === target) ?? large[large.length - 1]
  const swapsWith = contentName(other.content, day.underlying, day.ladder)
  const move = (id: string, by: -1 | 1) => () => {
    onGoal({ place: id, does: by < 0 ? 'up' : 'down' })
    list.move(id, by)
  }
  return (
    <div className={styles.list}>
      {charts.slice(big).map((chart, index) => (
        <ChartCard
          key={chart.id}
          big={false}
          {...{ chart, day, watch, draw, swapsWith }}
          at={big + index}
          of={charts.length}
          near={near.has(chart.id)}
          onContent={(content) => list.show(chart.id, content)}
          onLook={(look) => list.look(chart.id, look)}
          onUp={index === 0 ? undefined : move(chart.id, -1)}
          onDown={big + index === charts.length - 1 ? undefined : move(chart.id, 1)}
          onSwap={() => {
            onGoal({ place: other.id, does: 'swap' })
            list.swap(chart.id, other.id)
          }}
          onRemove={removal({ list, onGoal }, chart.id)}
        />
      ))}
      <AddChart list={list} onGoal={onGoal} className={styles.add} />
    </div>
  )
}
