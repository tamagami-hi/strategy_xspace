import { useMemo } from 'react'
import type { PictureAnswer } from '../api/types/whatif'
import { WhatIfChart, type ChartShown } from './WhatIfChart'
import type { NamedLevel } from './charts/levels'
import type { SeenHolder } from './charts/whatIfPane'
import { movedLines } from './charts/moved'
import { pictureKey } from './charts/picture'
import { useChartLevels } from './levels'
import { pointer } from './pointer'
import type { Switches } from './switches'
import { useShareHour, useShareMove } from './useShareHour'

export function PlacedChart({
  chart,
  picture,
  switches,
  pivots,
  seen,
}: {
  chart: ChartShown
  picture: PictureAnswer | null
  switches: Switches
  pivots: readonly NamedLevel[]
  seen: SeenHolder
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
      seen={seen}
      onPointer={pointer.put}
      watchPointer={pointer.watch}
    />
  )
}
