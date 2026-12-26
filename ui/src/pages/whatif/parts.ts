import { TimePart } from '../../whatif/TimePart'
import { TurnsPart } from '../../whatif/TurnsPart'
import { ChainPart } from '../../whatif/chain/ChainPart'
import { LinesPart } from '../../whatif/lines/LinesPart'
import { WhyPart } from '../../whatif/why/WhyPart'
import type { WhatIfPart } from '../../whatif/part'

export const PARTS: readonly WhatIfPart[] = [
  { id: 'lines', title: 'Lines', Body: LinesPart },
  { id: 'chain', title: 'Chain', Body: ChainPart },
  { id: 'why', title: 'Why', Body: WhyPart },
  { id: 'time', title: 'Time', Body: TimePart },
  { id: 'turns', title: 'Turns', words: 'Days that turn', Body: TurnsPart },
]
