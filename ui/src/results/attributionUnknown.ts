import type { AnalysisItem } from '../api/types/analyses'
import { counted } from '../format/counts'

const WHY: Record<string, string> = {
  no_risk_free_rate: 'no risk-free rate is entered for the day',
  no_market_data: "the day's per-second data would not open",
  no_session: 'no session is in force',
  axis_untrusted: "a schema-1 day's strikes may be the wrong ones",
  no_complete_read: 'no leg was read',
  gross_unknown: "the day's gross is unknown",
  gross_not_walked: "the legs' own walks do not add to the day's gross",
  no_carried_value: 'a leg came in with no closing value to start from',
  no_minute_file: 'no 1-minute file holds the day',
  minute_day_not_opened: "the day's 1-minute file would not open",
  not_in_chain_file: "the day's chain file does not list the option",
  no_iv_form: 'split before it worked out the volatility of candle days itself: work it out again',
  no_candle_folder: 'SSP_CANDLES_DIR is unset',
}

function unknownDays(item: AnalysisItem | undefined): [string, number][] {
  const found = item?.params?.unknown_days
  if (typeof found !== 'object' || found === null) {
    return []
  }
  return Object.entries(found).filter((entry): entry is [string, number] => typeof entry[1] === 'number')
}

export function unknownDaysText(item: AnalysisItem | undefined): string | null {
  const days = unknownDays(item)
  if (days.length === 0) {
    return null
  }
  const said = days.map(([code, count]) => `${counted(count, 'days')}, ${WHY[code] ?? code}`)
  return `Why days are unknown: ${said.join('; ')}.`
}
