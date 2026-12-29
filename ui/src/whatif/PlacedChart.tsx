import { useMemo } from 'react'
import type { PictureAnswer, WhatIfSetting } from '../api/types/whatif'
import { WhatIfChart, type ChartShown } from './WhatIfChart'
import type { NamedLevel } from './charts/levels'
import { closestUntil } from './charts/closest'
import { movedLines } from './charts/moved'
import { pictureKey } from './charts/picture'
import { useChartLevels } from './levels'
import { pointer } from './pointer'
import type { Switches } from './switches'
import { useShareHour, useShareMove } from './useShareHour'

export function PlacedChart({
  chart,
  picture,
  setting,
  switches,
  pivots,
}: {
  chart: ChartShown
  picture: PictureAnswer | null
  setting: WhatIfSetting
  switches: Switches
  pivots: readonly NamedLevel[]
}) {
  const { source } = chart
  const named = useChartLevels(pictureKey(source))
  const isSpot = source.kind === 'spot'
  const levels = useMemo(() => (isSpot ? [...pivots, ...named] : named), [isSpot, pivots, named])
  const [move] = useShareMove(chart.session.id)
  const hour = useShareHour(chart.session.id, picture?.version ?? null, isSpot ? move : null)
  const moved = useMemo(() => movedLines(hour.data), [hour.data])
  return (
    <WhatIfChart
      chart={chart}
      picture={picture}
      switches={switches}
      levels={levels}
      moved={moved}
      closestUntil={closestUntil(source, setting)}
      onPointer={pointer.put}
      watchPointer={pointer.watch}
    />
  )
}
