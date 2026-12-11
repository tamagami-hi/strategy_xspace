import type { DaySeries } from './daySeries'

interface Running {
  weighted: number
  weight: number
}

function weighed(running: Running, price: number | null, volume: number | null | undefined): Running {
  if (price === null || volume === null || volume === undefined || volume <= 0) {
    return running
  }
  return { weighted: running.weighted + price * volume, weight: running.weight + volume }
}

export function barVwap(series: DaySeries): DaySeries {
  let running: Running = { weighted: 0, weight: 0 }
  const value = series.value.map((price, at) => {
    running = weighed(running, price, series.volume?.[at])
    return running.weight > 0 ? running.weighted / running.weight : null
  })
  return { ts: series.ts, value, strike: null }
}
