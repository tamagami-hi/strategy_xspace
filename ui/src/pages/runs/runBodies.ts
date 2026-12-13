import type { Range } from '../../api/queries/strategies'
import type { RunFieldsBody } from '../../api/types/runs'
import { type CandleForm, type DataChoice, candlesOf, timeframeOf } from './dataChoice'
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

export function runParts(
  data: DataChoice | null,
  form: RunForm,
  { range, capital, oneMinuteOnly }: { range: Range; capital: number | null; oneMinuteOnly: string | null | undefined },
): RunPart[] {
  const seconds = fieldsOf(form, range, capital)
  const minutes = minutesOf(seconds, form, oneMinuteOnly)
  if (data === 'seconds') {
    return [{ suffix: null, fields: seconds }]
  }
  if (minutes === null) {
    return []
  }
  if (data === 'minutes') {
    return [{ suffix: null, fields: minutes }]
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
