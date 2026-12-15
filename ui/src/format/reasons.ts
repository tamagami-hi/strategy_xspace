const REASONS: Record<string, string> = {
  entry: 'entry',
  stop_loss: 'stop loss',
  target: 'target',
  trail: 'trailing stop',
  time_exit: 'exit time',
  overall_sl: 'overall stop loss',
  re_entry: 're-entry',
  expiry: 'expiry',
  signal: 'exit condition',
  entry_cancelled: 'entry cancelled',
}

export function isReason(text: string) {
  return text in REASONS
}

export function reasonName(reason: string) {
  return REASONS[reason] ?? reason.replaceAll('_', ' ')
}
