import type { PictureAnswer } from '../../api/types/whatif'
import type { EventKind, EventStretch, Explained } from '../../api/types/whatifEvents'
import { countText, counted } from '../../format/counts'
import { istTime } from '../../format/time'
import type { ChartSource } from '../../replay/charts/source'
import { pictureKey } from '../charts/picture'
import { earlierDays, haltCount, hasCome, inOrder, timesText } from './kinds'

export interface ShortWarning {
  kind: EventKind
  head: string
  rest: string
}

type Said = readonly [head: string, rest: string] | null
type Counted = EventStretch & { middle_times: number }

const OF_THE_PRICES: readonly EventKind[] = ['last_hour_of_expiry', 'last_half_hour_of_expiry']
const LAST_HOUR: Said = ['The last hour of an expiry day', ' was judged by no mark: nothing vouches for these prices.']
const MONTHLY: Said = ['Monthly expiry', ": its last half hour moves further than a weekly one's. The paths draw it so, and that has not passed its test yet."]

function countedIn({ stretches }: Explained, by: EventStretch['by']) {
  return stretches.find((each): each is Counted => each.by === by && each.middle_times !== null)
}

function notKnown({ earlier }: Explained) {
  return `: these paths do not know it.${earlier.days > 0 ? ' Look at the earlier ones.' : ''}`
}

function movedText(each: Explained, { days, middle_times: middle }: Counted, within = '') {
  return `n ${earlierDays(each, days)} the index moved ${timesText(middle)} as far as drawn${within}. Look at them.`
}

function budget(each: Explained): Said {
  const close = countedIn(each, 'close')
  if (close === undefined) {
    return ['Budget day', notKnown(each)]
  }
  return ['Budget day', close.middle_times > 1 ? `: these paths are too calm. O${movedText(each, close)}` : `: o${movedText(each, close)}`]
}

function policy(each: Explained, picture: PictureAnswer): Said {
  if (each.missing.stretches === 'no_stretch_left') {
    return null
  }
  const hour = countedIn(each, 'hour')
  if (each.at_ts === null || hour === undefined) {
    return ['The RBI decides today', notKnown(each)]
  }
  const within = hour.from_ts > each.at_ts ? ' in what is left of the hour after it' : ' within the hour after it'
  return [`The RBI ${hasCome(each, picture) ? 'decided' : 'decides'} at ${istTime(each.at_ts)}`, `: o${movedText(each, hour, within)}`]
}

function largeGap({ earlier: { days } }: Explained): Said {
  const such = days === 1 ? 'such day' : 'such days'
  return ['Large gap this morning', `: ${days === 0 ? 'no such day' : `${countText(days)} ${such}`} in the history.`]
}

function saidOf(each: Explained, picture: PictureAnswer): Said {
  switch (each.kind) {
    case 'budget':
      return budget(each)
    case 'policy':
      return policy(each, picture)
    case 'election':
      return ['The votes are counted today', notKnown(each)]
    case 'large_gap':
      return largeGap(each)
    case 'monthly_expiry':
      return MONTHLY
    case 'few_days':
      return ['Few days', `: this rests on ${counted(each.earlier.days, 'past days')}.`]
    case 'halt':
      return [haltCount(picture), '.']
    default:
      return LAST_HOUR
  }
}

export function warningsFor(picture: PictureAnswer | null, source: ChartSource): ShortWarning[] {
  if (picture === null || pictureKey(source) === null) {
    return []
  }
  const isPrice = source.kind !== 'spot'
  return inOrder(picture.explained ?? [])
    .filter(({ kind }) => OF_THE_PRICES.includes(kind) === isPrice)
    .flatMap((each) => {
      const said = saidOf(each, picture)
      return said === null ? [] : [{ kind: each.kind, head: said[0], rest: said[1] }]
    })
}
