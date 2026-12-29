import type { ComponentType } from 'react'
import type { PictureAnswer, WhatIfAsked, WhatIfOffer, WhatIfRefusedReason, WhatIfSetting, WhatIfState } from '../api/types/whatif'
import type { ReplaySession } from '../replay/useReplaySession'
import type { NamedChart } from './contents'
import type { Switches } from './switches'

export interface WhatIfPartProps {
  session: ReplaySession
  offer: WhatIfOffer
  setting: WhatIfSetting
  live: WhatIfState | null
  picture: PictureAnswer | null
  position: number
  shown: readonly string[]
  charts: readonly NamedChart[]
  switches: Switches
  asking: boolean
  refused: WhatIfRefusedReason | null
  onAsk: (asked: WhatIfAsked) => void
  onSwitches: (switches: Switches) => void
  onChart: (contract: string) => void
}

export interface WhatIfPart {
  id: string
  title: string
  words?: string
  Body: ComponentType<WhatIfPartProps>
}
