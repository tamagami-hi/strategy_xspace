import { useEffect, useState } from 'react'
import { type LayoutName, panesOf } from '../replay/charts/layouts'
import { type Content, nextContent, sameContent } from './contents'
import { type ChartLook, type ListedChart, listed, rememberView, rememberedView } from './remembered'
import { FIRST_SHARE } from './share'

type Charts = readonly ListedChart[]

function traded(charts: Charts, one: number, other: number): Charts {
  return charts.map((chart, at) => (at === one ? charts[other] : at === other ? charts[one] : chart))
}

function moved(charts: Charts, id: string, by: number): Charts {
  const from = charts.findIndex((each) => each.id === id)
  return traded(charts, from, from + by)
}

function swapped(charts: Charts, id: string, bigId: string): Charts {
  const small = charts.findIndex((each) => each.id === id)
  const large = charts.findIndex((each) => each.id === bigId)
  return small < 0 || large < 0 ? charts : traded(charts, small, large)
}

export function useCharts() {
  const [view, setView] = useState(rememberedView)
  const [share, divide] = useState(FIRST_SHARE)
  useEffect(() => rememberView(view), [view])
  const { charts, layout } = view
  const edit = (change: (charts: Charts) => Charts) => setView((held) => ({ ...held, charts: change(held.charts) }))
  const change = (id: string, next: Partial<Omit<ListedChart, 'id'>>) =>
    edit((held) => held.map((each) => (each.id === id ? { ...each, ...next } : each)))
  const add = (content: Content = nextContent(charts)) => {
    const chart = listed(content)
    edit((held) => [...held, chart])
    return chart.id
  }
  return {
    charts,
    layout,
    share,
    big: panesOf(layout),
    add,
    addOnce: (content: Content) => charts.find((each) => sameContent(each.content, content))?.id ?? add(content),
    remove: (id: string) => edit((held) => held.filter((each) => each.id !== id)),
    move: (id: string, by: number) => edit((held) => moved(held, id, by)),
    swap: (id: string, bigId: string) => edit((held) => swapped(held, id, bigId)),
    show: (id: string, content: Content) => change(id, { content }),
    look: (id: string, look: ChartLook) => change(id, { look }),
    lay: (next: LayoutName) => setView((held) => ({ ...held, layout: next })),
    divide,
  }
}

export type ChartsState = ReturnType<typeof useCharts>
