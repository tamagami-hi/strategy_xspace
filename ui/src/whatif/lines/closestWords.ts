import type { PictureAnswer, RankedPaths } from '../../api/types/whatif'
import { countText } from '../../format/counts'
import { istTime } from '../../format/time'
import { UNKNOWN } from '../../format/unknown'
import { whyMissing } from '../reasonWords'

const FIRST_RANKS_MS = 15 * 60_000
const PAISE_PER_POINT = 100
const WITHIN = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 1 })

export const ONWARD = 'Each line goes on from the present price, by the past days its path is made of.'
export const SO_FAR = 'Close so far says nothing certain about the rest of the day.'
const NO_INDEX = 'Not ranked: the index has no price since then.'

export function closestSince({ since_ts: since }: RankedPaths) {
  return `Closest to the market since ${istTime(since)}`
}

function pointsOf(paise: number | null) {
  return paise === null ? UNKNOWN : `${WITHIN.format(paise / PAISE_PER_POINT)} points`
}

export function closeCountText({ close_paths: close, within_paise: within }: RankedPaths, paths: number, underlying: string) {
  if (close === null) {
    return null
  }
  return close === 0
    ? `None of the ${countText(paths)} paths has stayed close to the market (within ${pointsOf(within)} on average).`
    : `${countText(close)} of ${countText(paths)} paths stayed within ${pointsOf(within)} of ${underlying} on average.`
}

export function whyNotRanked({ missing, since_ts: since }: RankedPaths) {
  if (missing.closest === undefined) {
    return null
  }
  if (missing.closest === 'too_early') {
    return `Too early to say. The paths are ranked from ${istTime(since + FIRST_RANKS_MS)}.`
  }
  return missing.closest === 'no_index' ? NO_INDEX : `Not ranked: ${whyMissing(missing, 'closest')}.`
}

export function closestNote(picture: PictureAnswer | null) {
  return picture?.ranked ? closestSince(picture.ranked) : null
}
