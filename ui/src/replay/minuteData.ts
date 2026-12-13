import type { ReplaySession } from './useReplaySession'

export function MINUTE_DATA(bar: string | null) {
  const bars = bar === null ? 'minute bars' : `${bar} minute bars`
  return `Minute data: the strategy follows FYERS' ${bars}, as the day's minutes-only run does`
}

export function minuteDataOf({ source, attached, bar }: Pick<ReplaySession, 'source' | 'attached' | 'bar'>) {
  return source === 'candles' && attached !== null ? MINUTE_DATA(bar ?? null) : null
}
