import type { ParamRef, SetupFilters } from '../../api/types/runs'

function vixText(vix: NonNullable<SetupFilters['vix']>) {
  const at = vix.at === 'entry' ? 'the entry' : "the day's open"
  const origin = vix.origin ? `, read from ${vix.origin}` : ''
  return `VIX ${vix.op} ${(vix.value_x100 / 100).toFixed(2)} at ${at}${origin}`
}

export function filtersText(filters: SetupFilters) {
  const dte = filters.dte === null ? 'every DTE' : `DTE ${filters.dte.join(', ')}`
  const weekdays = filters.weekdays === null ? 'every weekday' : filters.weekdays.join(', ')
  const vix = filters.vix === null ? 'no VIX rule' : vixText(filters.vix)
  const excluded = filters.excluded_dates?.length ? [`excluding ${filters.excluded_dates.join(', ')}`] : []
  return [dte, weekdays, vix, ...excluded].join('; ')
}

export function slippageText(percent: number | ParamRef | null) {
  if (percent === null) {
    return 'slippage unset'
  }
  return typeof percent === 'number' ? `slippage ${percent}% of premium` : `slippage from the parameter ${percent.param}`
}
