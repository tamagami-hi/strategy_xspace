import { TimePart } from '../../whatif/TimePart'
import { TurnsPart } from '../../whatif/TurnsPart'
import { LinesPart } from '../../whatif/lines/LinesPart'
import type { WhatIfPart } from '../../whatif/part'

export const PARTS: readonly WhatIfPart[] = [
  { id: 'lines', title: 'Lines', Body: LinesPart },
  { id: 'time', title: 'Time', Body: TimePart },
  { id: 'turns', title: 'Turns', words: 'Days that turn', Body: TurnsPart },
]
