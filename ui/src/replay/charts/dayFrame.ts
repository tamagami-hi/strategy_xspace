import { type IChartApi, type ISeriesApi, LineSeries, type UTCTimestamp } from 'lightweight-charts'
import { chartTime } from '../../charts/chartTime'
import { candleStart } from './candles'

const SECOND_MS = 1000
const UNSEEN = { lastValueVisible: false, priceLineVisible: false, crosshairMarkerVisible: false }

export interface DayFrame {
  set: (slots: readonly number[]) => void
  fit: (on: boolean) => void
  whole: () => void
  latest: (last: number | undefined, offset: number) => void
  stop: () => void
}

export function daySlots(origin: number, lastTs: number, width: number): number[] {
  const span = width * SECOND_MS
  const count = Math.floor((candleStart(lastTs, origin, width) - origin) / span) + 1
  return Array.from({ length: Math.max(count, 0) }, (_, at) => origin + at * span)
}

export function createDayFrame(chart: IChartApi): DayFrame {
  const frame: ISeriesApi<'Line'> = chart.addSeries(LineSeries, UNSEEN)
  const scale = chart.timeScale()
  let size = 0
  let fitted = false

  function pricesFitted() {
    chart.panes().forEach((_, pane) => {
      const prices = chart.priceScale('right', pane)
      if (!prices.options().autoScale) {
        prices.applyOptions({ autoScale: true })
      }
    })
  }

  function whole() {
    scale.setVisibleLogicalRange({ from: 0, to: Math.max(size - 1, 0) })
    pricesFitted()
  }

  function resized() {
    if (fitted) {
      whole()
    }
  }

  scale.subscribeSizeChange(resized)
  return {
    set(slots) {
      size = slots.length
      frame.setData(slots.map((ts) => ({ time: chartTime(ts) })))
    },
    fit(on) {
      fitted = on
      chart.applyOptions({ timeScale: { allowShiftVisibleRangeOnWhitespaceReplacement: !on } })
    },
    whole,
    latest(last, offset) {
      const shown = scale.getVisibleLogicalRange()
      const at = last === undefined ? null : scale.timeToIndex(last as UTCTimestamp, true)
      if (shown === null || at === null || at + offset >= shown.to - shown.from) {
        scale.scrollToRealTime()
        return
      }
      scale.setVisibleLogicalRange({ from: 0, to: at + offset })
    },
    stop: () => scale.unsubscribeSizeChange(resized),
  }
}
