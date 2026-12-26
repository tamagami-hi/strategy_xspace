import type { PictureAnswer, RankedPaths } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import { whyMissing } from '../reasonWords'

const FIRST_SCORES_MS = 15 * 60_000

export const HOW_WELL =
  'How well a path has fitted until now, from 1 to 100. It is no percentage, and a path that has fitted so far need not fit for the rest of the day.'
export const NONE_IS_NEAR = 'Today runs like none of the drawn paths.'
const NO_INDEX = 'No score: the index has no price since then.'

export function closestSince({ since_ts: since }: RankedPaths) {
  return `Closest so far, since ${istTime(since)}`
}

export function whyNoScore({ missing, closest, since_ts: since }: RankedPaths) {
  if (closest.length > 0) {
    return null
  }
  if (missing.closest === 'too_early') {
    return `Too early to say. The first scores come at ${istTime(since + FIRST_SCORES_MS)}.`
  }
  return missing.closest === 'no_index' ? NO_INDEX : `No score: ${whyMissing(missing, 'closest')}.`
}

export function closestNote(picture: PictureAnswer | null) {
  return picture?.ranked ? closestSince(picture.ranked) : null
}
