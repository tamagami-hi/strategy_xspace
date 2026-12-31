import type { WhatIfOffer, WhatIfSetting } from '../api/types/whatif'
import { countText } from '../format/counts'

type Offered = Pick<WhatIfOffer, 'watch'>

const NEAR_THE_EXPIRY = 1
const SUCH_DAYS = 'days with 0 or 1 day left'
const NOT_READ = "How the straddle's band did lately is not known: the file with its days could not be read."

function lastDays({ watch }: Offered, { day }: Pick<WhatIfSetting, 'day'>) {
  return watch.straddle_band?.after_each_day.findLast((each) => each.day < day) ?? null
}

export interface BandWarning {
  head: string
  rest: string
  whole: string
}

export function bandWarning(offer: Offered, setting: Pick<WhatIfSetting, 'day' | 'days_left'>): BandWarning | null {
  const last = lastDays(offer, setting)
  if (last === null || !last.warns || setting.days_left > NEAR_THE_EXPIRY) {
    return null
  }
  const missed = `on ${countText(last.counted - last.inside)} of the last ${countText(last.counted)}`
  return {
    head: 'Careful',
    rest: `: the straddle left its band ${missed} days`,
    whole: `Careful: ${missed} ${SUCH_DAYS}, the straddle stood outside its band an hour later. The bands may be too narrow or too high just now.`,
  }
}

export function bandText(offer: Offered, setting: Pick<WhatIfSetting, 'day'>): string | null {
  const { straddle_band: band } = offer.watch
  if (band === undefined) {
    return null
  }
  if (band.reason !== undefined) {
    return NOT_READ
  }
  const { counted, inside } = lastDays(offer, setting) ?? { counted: 0, inside: 0 }
  return counted < band.last_days
    ? `The straddle's band: ${countText(counted)} of ${countText(band.last_days)} days counted so far.`
    : `The straddle stood inside its band an hour later on ${countText(inside)} of the last ${countText(counted)} ${SUCH_DAYS}.`
}
