import type { IChartApi } from 'lightweight-charts'

export interface SteadyAxis {
  drawn: () => void
  afresh: () => void
  stop: () => void
}

export function holdAxisWidth(chart: IChartApi): SteadyAxis {
  const scale = chart.timeScale()
  let held = 0
  let frame: number | null = null

  function hold() {
    frame = null
    const width = chart.priceScale('right').width()
    if (width > held) {
      held = width
      chart.applyOptions({ rightPriceScale: { minimumWidth: width } })
    }
  }

  function drawn() {
    frame ??= requestAnimationFrame(hold)
  }

  function forget() {
    if (frame !== null) {
      cancelAnimationFrame(frame)
      frame = null
    }
  }

  scale.subscribeSizeChange(drawn)
  return {
    drawn,
    afresh() {
      forget()
      if (held > 0) {
        held = 0
        chart.applyOptions({ rightPriceScale: { minimumWidth: 0 } })
      }
      drawn()
    },
    stop() {
      scale.unsubscribeSizeChange(drawn)
      forget()
    },
  }
}
