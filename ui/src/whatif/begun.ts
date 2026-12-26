import type { WhatIfSetting } from '../api/types/whatif'
import type { Question } from './address'

export interface BegunWhatIf {
  question: Question
  setting: WhatIfSetting
  olderRule: number | null
}
