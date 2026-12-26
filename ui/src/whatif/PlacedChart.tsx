import { useMemo } from 'react'
import type { PictureAnswer, WhatIfOffer } from '../api/types/whatif'
import { WhatIfChart, type ChartShown } from './WhatIfChart'
import type { NamedLevel } from './charts/levels'
import type { SeenHolder } from './charts/whatIfPane'
import { pictureKey } from './charts/picture'
import { useChartLevels } from './levels'
import { pointer } from './pointer'
import type { Switches } from './switches'
import { trustOf } from './trust'

export function PlacedChart({
  chart,
  picture,
  switches,
  marks,
  pivots,
  seen,
}: {
  chart: ChartShown
  picture: PictureAnswer | null
  switches: Switches
  marks: WhatIfOffer['marks']
  pivots: readonly NamedLevel[]
  seen: SeenHolder
}) {
  const { source } = chart
  const named = useChartLevels(pictureKey(source))
  const isSpot = source.kind === 'spot'
  const levels = useMemo(() => (isSpot ? [...pivots, ...named] : named), [isSpot, pivots, named])
  return (
    <WhatIfChart
      chart={chart}
      picture={picture}
      switches={switches}
      trusted={trustOf(marks, source)}
      levels={levels}
      seen={seen}
      onPointer={pointer.put}
      watchPointer={pointer.watch}
    />
  )
}
