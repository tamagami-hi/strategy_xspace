import { useEffect, useState } from 'react'
import { type Content, nextContent } from './contents'
import { type ChartLook, type ListedChart, listed, rememberCharts, rememberedCharts } from './remembered'

function moved(charts: readonly ListedChart[], id: string, by: number) {
  const from = charts.findIndex((each) => each.id === id)
  const to = from + by
  if (from < 0 || to < 0 || to >= charts.length) {
    return charts
  }
  return charts.toSpliced(from, 1).toSpliced(to, 0, charts[from])
}

export function useChartList() {
  const [charts, setCharts] = useState<readonly ListedChart[]>(rememberedCharts)
  useEffect(() => rememberCharts(charts), [charts])
  const changed = (id: string, change: Partial<Omit<ListedChart, 'id'>>) =>
    setCharts((held) => held.map((each) => (each.id === id ? { ...each, ...change } : each)))
  return {
    charts,
    add: () => {
      const chart = listed(nextContent(charts))
      setCharts([...charts, chart])
      return chart.id
    },
    remove: (id: string) => setCharts((held) => held.filter((each) => each.id !== id)),
    move: (id: string, by: number) => setCharts((held) => moved(held, id, by)),
    show: (id: string, content: Content) => changed(id, { content }),
    look: (id: string, look: ChartLook) => changed(id, { look }),
  }
}

export type ChartListState = ReturnType<typeof useChartList>
