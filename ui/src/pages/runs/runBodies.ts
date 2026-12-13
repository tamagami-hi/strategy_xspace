import type { Range } from '../../api/queries/strategies'
import type { RunFieldsBody } from '../../api/types/runs'
import { type CandleForm, type DataChoice, candlesOf, candlesUntouched, timeframeOf } from './dataChoice'
import { type RunForm, fieldsOf } from './setup'

export interface RunPart {
  suffix: string | null
  fields: RunFieldsBody
}

type Fields = Omit<RunFieldsBody, 'date_from' | 'date_to'>

export function minutesOf<T extends Fields>(seconds: T, form: CandleForm, oneMinuteOnly: string | null | undefined): T | null {
  const candles = candlesOf(form)
  const timeframe = timeframeOf(form, oneMinuteOnly)
  if (candles === null || timeframe === '') {
    return null
  }
  return { ...seconds, data_mode: 'ohlc', bar_timeframe: timeframe, fill_model: 'next_bar_open', fill_delay_seconds: null, candles }
}

export function firstOf<T extends Fields>(seconds: T, minutes: T, prefer: 'seconds' | 'minutes'): T {
  return { ...seconds, data_mode: 'hybrid', bar_timeframe: minutes.bar_timeframe, candles: minutes.candles && { ...minutes.candles, prefer } }
}

interface Settings {
  range: Range
  capital: number | null
  oneMinuteOnly: string | null | undefined
  fills?: boolean
}

export function runParts(data: DataChoice | null, form: RunForm, { range, capital, oneMinuteOnly, fills = false }: Settings): RunPart[] {
  const seconds = fieldsOf(form, range, capital)
  const minutes = minutesOf(seconds, form, oneMinuteOnly)
  if (data === 'seconds') {
    if (!fills || candlesUntouched(form)) {
      return [{ suffix: null, fields: seconds }]
    }
    return minutes === null ? [] : [{ suffix: null, fields: firstOf(seconds, minutes, 'seconds') }]
  }
  if (minutes === null) {
    return []
  }
  if (data === 'minutes') {
    return [{ suffix: null, fields: fills ? firstOf(seconds, minutes, 'minutes') : minutes }]
  }
  return data === 'both'
    ? [
        { suffix: 'per second', fields: seconds },
        { suffix: `${minutes.bar_timeframe} candles`, fields: minutes },
      ]
    : []
}

export function namedPart(name: string, suffix: string | null) {
  return suffix === null ? name : `${name}, ${suffix}`
}
