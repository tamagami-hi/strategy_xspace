import type { ShareAnswer } from '../../api/types/whatifShare'
import type { TimedLevels } from './levels'
import { levelsOf } from './picture'

export interface MovedLine extends TimedLevels {
  words: string
  isMiddle: boolean
}

export const NO_MOVED: readonly MovedLine[] = []

export function movedLines(answer: ShareAnswer | undefined): readonly MovedLine[] {
  const levels = answer?.asked?.levels ?? null
  if (levels === null) {
    return NO_MOVED
  }
  const { minutes, p5, p50, p95 } = levels
  return [
    { words: 'With the move, low', isMiddle: false, minutes, levels: levelsOf(p5) },
    { words: 'With the move, middle', isMiddle: true, minutes, levels: levelsOf(p50) },
    { words: 'With the move, high', isMiddle: false, minutes, levels: levelsOf(p95) },
  ]
}
