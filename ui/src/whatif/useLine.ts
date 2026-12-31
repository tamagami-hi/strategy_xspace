import type { PictureAnswer, WhatIfLineName, WhatIfSetting } from '../api/types/whatif'
import { useKept } from '../pages/shell/kept'
import { LINES } from './greekMeasures'

const FIRST_START_MS = 5 * 60_000

export interface Minute {
  ts: number
  isPointed: boolean
}

export function offeredLines({ line: added }: Pick<WhatIfSetting, 'line'>): readonly WhatIfLineName[] {
  return LINES.filter((line) => line !== 'added' || added !== null)
}

export function useLine(setting: Pick<WhatIfSetting, 'line'>) {
  const [kept, choose] = useKept<WhatIfLineName>('whatif:line', 'normal')
  const offered = offeredLines(setting)
  return { line: offered.includes(kept) ? kept : 'normal', offered, choose }
}

export function passedMinute(pointing: number | null, now: number | null, opens: number): number | null {
  return pointing !== null && now !== null && pointing >= opens + FIRST_START_MS && pointing < now ? pointing : null
}

export function minuteOn(line: WhatIfLineName, pointed: number | null, { minute_ts: now, closes_ts: closes }: PictureAnswer, { start_ts: start }: WhatIfSetting): Minute {
  const [first, last] = line === 'real' ? [start, now] : [now, closes]
  return pointed !== null && pointed >= first && pointed <= last ? { ts: pointed, isPointed: true } : { ts: now, isPointed: false }
}
