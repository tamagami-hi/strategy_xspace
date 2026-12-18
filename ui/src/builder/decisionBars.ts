export const DECISION_BARS = ['1m', '3m', '5m', '10m', '15m', '30m', '60m'] as const
export type DecisionBars = 'none' | (typeof DECISION_BARS)[number]
export const DECISION_BAR_CHOICES = ['none', ...DECISION_BARS] as const
