import { type IChartApi, type ISeriesApi, type SeriesMarker, type Time, createSeriesMarkers } from 'lightweight-charts'
import { rootFontPixels } from './figures'
import { toldApart, unseen } from './fillMarks'

const ARROW_ROOM_REM = 0.375

export function createMarkLayer(chart: IChartApi, series: ISeriesApi<'Line'>, onCrowded: (crowded: boolean) => void) {
  const markers = createSeriesMarkers(series, [])
  const scale = chart.timeScale()
  let arrows: readonly SeriesMarker<Time>[] = []
  let crowded: boolean | null = null

  function judge() {
    const inView = scale.getVisibleRange()
    const across = {
      width: scale.width(),
      room: ARROW_ROOM_REM * rootFontPixels(),
      xOf: (time: Time) => scale.timeToCoordinate(time),
    }
    const next = inView !== null && !toldApart(arrows, inView, across)
    if (next !== crowded) {
      crowded = next
      markers.setMarkers(next ? unseen(arrows) : [...arrows])
      onCrowded(next)
    }
  }

  scale.subscribeVisibleLogicalRangeChange(judge)
  scale.subscribeSizeChange(judge)

  return {
    draw(next: readonly SeriesMarker<Time>[]) {
      arrows = next
      crowded = null
      judge()
    },
  }
}
