const NAMES: Record<string, string> = {
  vix_bucket: 'VIX bucket',
  realised_vol_tercile: 'Realised volatility',
  trend: 'Trend',
  gap: 'Opening gap',
}

export function regimeName(kind: string) {
  return NAMES[kind] ?? kind
}
