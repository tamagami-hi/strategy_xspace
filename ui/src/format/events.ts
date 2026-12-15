export const EVENTS = [
  ['adjustment', 'Lazy leg opened by a stop or target'],
  ['condition_true', 'A condition held'],
  ['cross_fired', 'A crossing fired'],
  ['decisions_held', 'Decisions held: a frame over 5 s old'],
  ['decisions_held_to_close', 'Decisions held to the close'],
  ['decisions_resumed', 'Decisions resumed'],
  ['entry_missed', 'Entry missed'],
  ['entry_unfilled', 'Entry not filled'],
  ['expiry_session_missing', 'Expiry session missing'],
  ['filled_at_decision_touch', "Filled at the decision's touch"],
  ['filter_not_applied', 'Filter not applied'],
  ['gap', 'Gap in the data'],
  ['holding_gap', 'Gap while holding'],
  ['holding_mark', 'Position marked overnight'],
  ['holding_unclosed', 'Position left open'],
  ['order', 'Order'],
  ['order_lapsed', 'Order lapsed'],
  ['order_refused', 'Order refused'],
  ['overall_risk_resumed', 'Overall risk resumed'],
  ['overall_risk_suspended', 'Overall risk suspended: a leg has no price'],
  ['re_entry_armed', 'Re-entry armed'],
  ['settlement', 'Expiry settlement'],
  ['skip_filter', 'Day skipped by a filter'],
  ['unfilled_at_close', 'Not filled by the close'],
  ['warning', 'Warning'],
] as const

const NAMES = new Map<string, string>(EVENTS)

export function eventName(kind: string) {
  return NAMES.get(kind) ?? kind.replaceAll('_', ' ')
}
