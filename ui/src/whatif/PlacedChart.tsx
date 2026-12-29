import { useMemo } from 'react'
import type { PictureAnswer, WhatIfOffer } from '../api/types/whatif'
import { WhatIfChart, type ChartShown } from './WhatIfChart'
import type { EventKind } from '../api/types/whatifEvents'
import type { NamedLevel } from './charts/levels'
import type { SeenHolder } from './charts/whatIfPane'
import { movedLines } from './charts/moved'
import { pictureKey } from './charts/picture'
import { ShortWarnings } from './events/ShortWarnings'
import { warningsFor } from './events/warnings'
import { useChartLevels } from './levels'
import { pointer } from './pointer'
import type { Switches } from './switches'
import { trustOf } from './trust'
import { useShareHour, useShareMove } from './useShareHour'

export function PlacedChart({
  chart,
  picture,
  switches,
  marks,
  laid,
  pivots,
  seen,
  onExplain,
}: {
  chart: ChartShown
  picture: PictureAnswer | null
  switches: Switches
  marks: WhatIfOffer['marks']
  laid: readonly string[]
  pivots: readonly NamedLevel[]
  seen: SeenHolder
  onExplain: (kind: EventKind) => void
}) {
  const { source } = chart
  const named = useChartLevels(pictureKey(source))
  const isSpot = source.kind === 'spot'
  const levels = useMemo(() => (isSpot ? [...pivots, ...named] : named), [isSpot, pivots, named])
  const [move] = useShareMove(chart.session.id)
  const hour = useShareHour(chart.session.id, picture?.version ?? null, isSpot ? move : null)
  const moved = useMemo(() => movedLines(hour.data), [hour.data])
  const warnings = warningsFor(picture, source)
  return (
    <WhatIfChart
      chart={chart}
      picture={picture}
      switches={switches}
      trusted={trustOf(marks, source)}
      laid={laid}
      levels={levels}
      moved={moved}
      seen={seen}
      said={warnings.length > 0 ? <ShortWarnings warnings={warnings} onExplain={onExplain} /> : null}
      onPointer={pointer.put}
      watchPointer={pointer.watch}
    />
  )
}
