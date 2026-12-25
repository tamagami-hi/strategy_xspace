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
    const room = scale.width() / (ARROW_ROOM_REM * rootFontPixels())
    const next = inView !== null && !toldApart(arrows, inView, room)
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
