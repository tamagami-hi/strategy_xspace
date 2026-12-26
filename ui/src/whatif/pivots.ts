import { useMemo } from 'react'
import type { PictureAnswer, PivotLevels, PivotName } from '../api/types/whatif'
import { countText } from '../format/counts'
import { dayText } from './lines/words'

export interface PivotLine {
  id: string
  words: string
  look: 'pivot'
  paise: number
}

type Level = PivotLevels['levels'][number]

const NONE: readonly PivotLine[] = []
const NAMES: Partial<Record<PivotName, string>> = {
  low: 'Low of the day before',
  close: 'Close of the day before',
  high: 'High of the day before',
  P: 'Pivot',
  central_lower: 'Central range, lower end',
  central_upper: 'Central range, upper end',
}
const DAY_BEFORE_NOT_HELD = 'day_before_not_held'
const NOT_HELD = 'No levels: the day before this one is not held.'
const NO_LEVELS = 'No levels came with this picture.'
const NO_COUNT_YET = 'How many paths reach each is not shown: not tested yet.'
const HOW_COUNTED = "How many paths reach each by the close is counted by the minutes' closes."

function spotOf(picture: PictureAnswer | null) {
  return picture?.charts.find(({ of }) => of === 'spot')
}

function wordsOf({ name, passed, reached_by: reached }: Level, paths: number, isJudged: boolean) {
  const known = NAMES[name] ?? name
  if (passed === true) {
    return `${known}, passed already`
  }
  return isJudged && passed === false && reached !== null ? `${known}: ${countText(reached)} of ${countText(paths)} paths reach it` : known
}

function pivotLines(picture: PictureAnswer | null, isJudged: boolean): readonly PivotLine[] {
  const levels = spotOf(picture)?.pivots?.levels
  if (picture === null || levels === undefined) {
    return NONE
  }
  return levels.flatMap((level) =>
    level.paise === null
      ? []
      : [{ id: `pivot ${level.name}`, words: wordsOf(level, picture.paths, isJudged), look: 'pivot' as const, paise: level.paise }],
  )
}

export function usePivotLines(picture: PictureAnswer | null, { isShown, isJudged }: { isShown: boolean; isJudged: boolean }) {
  return useMemo(() => (isShown ? pivotLines(picture, isJudged) : NONE), [picture, isShown, isJudged])
}

export function pivotNote(picture: PictureAnswer | null, isJudged: boolean): string | null {
  const spot = spotOf(picture)
  if (spot === undefined) {
    return null
  }
  if (spot.pivots === null) {
    const why: string | undefined = spot.missing.pivots
    return why === DAY_BEFORE_NOT_HELD ? NOT_HELD : NO_LEVELS
  }
  return `Marks from ${dayText(spot.pivots.session)} alone, and no force: no path knows a level. ${isJudged ? HOW_COUNTED : NO_COUNT_YET}`
}
