import { DictionaryPart } from '../../whatif/DictionaryPart'
import { TimePart } from '../../whatif/TimePart'
import { TurnsPart } from '../../whatif/TurnsPart'
import { BasisPart } from '../../whatif/basis/BasisPart'
import { ChainPart } from '../../whatif/chain/ChainPart'
import { LinesPart } from '../../whatif/lines/LinesPart'
import { TablePart } from '../../whatif/table/TablePart'
import { WhyPart } from '../../whatif/why/WhyPart'
import type { WhatIfPart } from '../../whatif/part'

export const PARTS: readonly WhatIfPart[] = [
  { id: 'lines', title: 'Lines', Body: LinesPart },
  { id: 'chain', title: 'Chain', Body: ChainPart },
  { id: 'why', title: 'Why', Body: WhyPart },
  { id: 'time', title: 'Time', Body: TimePart },
  { id: 'turns', title: 'Turns', words: 'Days that turn', Body: TurnsPart },
  { id: 'basis', title: 'Basis', words: 'What it rests on', Body: BasisPart },
  { id: 'table', title: 'Table', Body: TablePart },
  { id: 'dictionary', title: 'Dictionary', words: 'What the words mean', Body: DictionaryPart },
]
