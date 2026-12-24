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
  mcp_off: 'Claude is switched off for everyone',
  mcp_not_configured: 'the server has no Access application for Claude yet',
  mcp_unknown_client: 'no connection has this Client ID',
  mcp_revoked: 'the connection was revoked',
  mcp_others: 'more callers were refused this hour than the log lists',
  account_disabled: "the user's account is disabled",
  password_change_required: 'the user has not changed the first password yet',
  token_missing: 'no service token came with the request',
  token_expired: 'the service token had expired',
}

export function isReason(text: string) {
  return text in REASONS
}

export function reasonName(reason: string) {
  return REASONS[reason] ?? reason.replaceAll('_', ' ')
}
