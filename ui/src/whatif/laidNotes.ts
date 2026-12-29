import type { WhatIfNote, WhatIfOffer, WhatIfSetting } from '../api/types/whatif'
import type { ChartSource } from '../replay/charts/source'
import { counted } from '../format/counts'

type About = WhatIfNote['about']
type Start = Pick<WhatIfSetting, 'days_left' | 'strikes'>

const FAR = 0.015
const NAMES: Readonly<Record<About, string>> = {
  paths: 'The paths',
  straddle: 'The straddle',
  near_options: 'Options less than 1.5% from the money',
  far_options: 'Options 1.5% from the money or further',
}

function aboutOf(source: ChartSource, atTheMoney: number | null): About | null {
  switch (source.kind) {
    case 'spot':
      return 'paths'
    case 'atm_straddle':
    case 'straddle':
      return 'straddle'
    case 'ce':
    case 'pe':
      if (atTheMoney === null) return null
      return Math.abs(source.strike - atTheMoney) >= FAR * atTheMoney ? 'far_options' : 'near_options'
    default:
      return null
  }
}

function holdsWith(left: number) {
  return ({ days_left: days }: WhatIfNote) => days === null || days.includes(left)
}

export function notesOn(source: ChartSource, { notes }: Pick<WhatIfOffer, 'notes'>, { days_left: left, strikes }: Start): string[] {
  const about = aboutOf(source, strikes.at_the_money_paise)
  return notes.filter((note) => note.about === about && holdsWith(left)(note)).map(({ words }) => words)
}

export function otherNotes({ notes }: Pick<WhatIfOffer, 'notes'>, { days_left: left, strikes }: Start, shown: readonly ChartSource[]): string[] {
  const told = shown.map((source) => aboutOf(source, strikes.at_the_money_paise))
  const when = left === 0 ? 'on the expiry day' : `${counted(left, 'days')} before the expiry`
  return notes.filter((note) => holdsWith(left)(note) && !told.includes(note.about)).map(({ about, days_left: days, words }) => `${NAMES[about]}${days === null ? '' : `, ${when}`}: ${words}`)
}
