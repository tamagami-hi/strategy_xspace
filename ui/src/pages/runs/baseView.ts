import type { BaseFilters } from '../../api/types'

export function filtersText(filters: BaseFilters) {
  const dte = filters.dte === null ? 'every DTE' : `DTE ${filters.dte.join(', ')}`
  const weekdays = filters.weekdays === null ? 'every weekday' : filters.weekdays.join(', ')
  const vix =
    filters.vix === null
      ? 'no VIX rule'
      : `VIX ${filters.vix.op} ${(filters.vix.value_x100 / 100).toFixed(2)} at ${filters.vix.at === 'entry' ? 'the entry' : "the day's open"}`
  return `${dte}; ${weekdays}; ${vix}`
}

export function slippageText(percent: number | null) {
  return percent === null ? 'slippage unset' : `slippage ${percent}% of premium`
}
