export const DECISION_GROUPS = [
  {
    name: 'Entry and expiry',
    about: 'P&L per position by the time of entry, and the expiry day against the day before it, by underlying.',
    analyses: ['entry'],
  },
  {
    name: 'Filters and day types',
    about:
      'P&L per position by what is known at entry: the India VIX percentile at entry, the opening gap and the events of the entry day.',
    analyses: ['filters', 'events'],
  },
  {
    name: 'Describe the day',
    about:
      "P&L per position by the shape of the day, known at the close, and by its IV less the volatility realised over its hold, known at its exit: each describes what happened and cannot filter an entry.",
    analyses: ['described'],
  },
  {
    name: 'Stops, targets and premium',
    about:
      'How far each position went against and for its credit, what a stop or a target there would have booked, the best of them in sample beside the one picked on the first half of the days and tried on the second, and how much of the premium was kept.',
    analyses: ['exits'],
  },
  {
    name: 'Triggers and costs',
    about:
      "What each exit rule, each re-entry and each adjustment earned after costs, each adjustment against holding the stopped leg to the position's own exit, and the net P&L at other slippage percentages.",
    analyses: ['triggers', 'holding', 'cost_sensitivity'],
  },
  {
    name: 'Tail and margin',
    about: 'The worst days with their regime labels, and the worst open loss against SPAN margin.',
    analyses: ['tail'],
  },
  {
    name: 'Walk-forward',
    about: 'The out-of-sample windows stitched together, and whether the chosen parameters sit on a plateau.',
    analyses: ['walk_forward'],
  },
] as const

export const DECISION_ITEMS: Record<string, string> = {
  'entry.positions': 'Positions counted',
  'entry.dte0_less_dte1': 'Expiry day less the day before, mean net P&L per position',
  'filters.vix_percentile': 'Positions by India VIX percentile at entry',
  'filters.iv_percentile': 'Positions by opening IV percentile',
  'filters.gap_size': 'Positions by opening gap',
  'filters.day_shape': 'Positions by shape of the day',
  'filters.iv_minus_realised': 'Positions by IV less realised over the hold',
  'described.day_shape': 'Positions by shape of the day',
  'described.iv_minus_realised': 'Positions by IV less realised over the hold',
  'events.event_day': 'Positions on a day the event calendar covers',
  'events.kind': 'Positions on a day the calendar lists an event',
  'exits.mae_share': 'Worst open P&L over the credit, median',
  'exits.mfe_share': 'Best open P&L over the credit, median',
  'exits.premium_captured': 'Premium kept, mean share of the credit',
  'exits.mtm_path': 'Positions with a minute path of their open P&L',
  'exits.stop_in_sample': 'Best stop in sample, change in net P&L',
  'exits.stop_split_half': 'Stop picked on the first half, change in net P&L on the second',
  'exits.target_in_sample': 'Best target in sample, change in net P&L',
  'exits.target_split_half': 'Target picked on the first half, change in net P&L on the second',
  'triggers.re_entries': 'Legs entered again',
  'triggers.re_entry_net_pnl': 'Net P&L per re-entered leg, mean',
  'triggers.adjustments': 'Adjustments, each a stop or target that opened lazy legs',
  'triggers.adjustment_net_pnl': "The added legs' net P&L per adjustment, mean",
  'holding.over_holding_on': 'Each adjustment over holding on, mean',
  'cost_sensitivity.net_pnl_at_0pct': 'Net P&L at 0% slippage, charges as run',
  'cost_sensitivity.net_pnl_at_0_5pct': 'Net P&L at 0.5% slippage, charges as run',
  'cost_sensitivity.net_pnl_at_1pct': 'Net P&L at 1% slippage, charges as run',
  'cost_sensitivity.net_pnl_at_2pct': 'Net P&L at 2% slippage, charges as run',
  'tail.worst_day': 'Worst day',
  'tail.worst_intraday_on_margin': 'Worst open loss over the margin held',
  'tail.return_on_margin': 'Mean daily return on SPAN margin',
  'walk_forward.net_pnl': 'Net P&L out of sample, stitched',
  'walk_forward.max_drawdown': 'Maximum drawdown out of sample, stitched',
  'walk_forward.plateau': 'Neighbours of the chosen parameters over the chosen, median of the windows',
  'walk_forward.efficiency': 'Walk-forward efficiency, a note on short windows',
}

export const DECISION_FIGURES: Record<string, readonly [title: string, line: string]> = {
  entry_time: [
    'By time of entry, per position',
    'The mean net P&L per position of each five-minute entry bucket, with its 95% interval clustered by day.',
  ],
  entry_dte: ['By days to expiry, per position', 'The mean net P&L per position at each DTE, with its 95% interval clustered by day.'],
  filters_vix_percentile: [
    'By India VIX percentile at entry',
    "The mean net P&L per position by where India VIX at its entry stood against the closes of the sessions before it, in quarters; VIX is a 30-day index, so the quarter carries no expiry-day pattern.",
  ],
  filters_iv_percentile: [
    'By opening IV percentile',
    "The mean net P&L per position by where the day's opening ATM IV stood against the closes before it.",
  ],
  filters_gap_size: ['By opening gap', 'The mean net P&L per position by the size of the opening gap, in thirds.'],
  filters_day_shape: [
    'By shape of the day',
    "The mean net P&L per position on range, mixed and trend days; the shape is known only at the day's close.",
  ],
  filters_iv_minus_realised: [
    'By IV less realised',
    "The mean net P&L per position by its IV at entry less the volatility realised over its hold, in quarters of its percentile among the earlier holds; known only at the position's exit.",
  ],
  described_day_shape: [
    'By shape of the day',
    "The mean net P&L per position on range, mixed and trend days; the shape is known only at the day's close.",
  ],
  described_iv_minus_realised: [
    'By IV less realised',
    "The mean net P&L per position by its IV at entry less the volatility realised over its hold, in quarters of its percentile among the earlier holds; known only at the position's exit.",
  ],
  events_event_day: [
    'On event days and other days',
    "The mean net P&L per position entered on a day the admin's event calendar lists an event, and on a day inside a span it lists in full with none.",
  ],
  events_kind: [
    'By kind of event',
    'The mean net P&L per position by each kind of event on its entry day; a position on a day of two kinds counts in each.',
  ],
  exits_stop_sweep: [
    'A stop at each share of the credit',
    "The net P&L had every position been stopped when its worst open loss reached each share of its credit, filled at that level less the view's slippage percentage; the best of the levels some position reached is marked, chosen on the same positions, and none when no level fired.",
  ],
  exits_target_sweep: [
    'A target at each share of the credit',
    "The net P&L had every position been closed when its best open P&L reached each share of its credit, filled at that level less the view's slippage percentage; the best of the levels some position reached is marked, chosen on the same positions, and none when no level fired.",
  ],
  exits_mae: ['Worst open P&L over the credit', "How far each position went against it, as a share of its credit."],
  exits_premium_captured: ['Premium kept', 'The gross P&L of each position as a share of the credit it took.'],
  exits_mtm_path: [
    'Mean open P&L by minute from the entry, of the positions still open',
    'The mean open P&L each minute after the entry of the positions still open at that minute, so later minutes show only those that lasted; gross and as executed, with a 95% interval clustered by entry day. A per-side strategy’s sides opened at one second are one path, summed; a position open beside another is left out.',
  ],
  triggers_exit_reason: ['By exit rule', 'The mean net P&L per leg after costs of each rule that closed it.'],
  triggers_re_entry: ['By re-entry', 'The mean net P&L per leg after costs of the first entry and each re-entry.'],
  triggers_adjustment: [
    'By adjustment',
    "The mean net P&L per leg after costs of the lazy legs each stop or target opened, by the rule that opened them: the added legs' own net P&L, with the stopped leg's path after its stop not counted.",
  ],
  cost_sensitivity: [
    'Net P&L by slippage percentage, charges as run',
    "The view's net P&L at 0, 0.5, 1 and 2% slippage, applied as the run's adjustment applies it, less the charges as run, not charged again at the moved prices.",
  ],
}

export const STORED_AS: Record<string, string> = {
  filters_iv_percentile: 'filters_vix_percentile',
  'filters.day_shape': 'described.day_shape',
  'filters.iv_minus_realised': 'described.iv_minus_realised',
  filters_day_shape: 'described_day_shape',
  filters_iv_minus_realised: 'described_iv_minus_realised',
}

const PLATEAU = /^walk_forward_plateau_(\d+)$/

export function plateauFigure(name: string): readonly [title: string, line: string] | null {
  const window = PLATEAU.exec(name)?.[1]
  if (window === undefined) {
    return null
  }
  return [
    `The objective over the grid in sample, window ${window}`,
    "Each in-sample trial's objective over the swept values; a chosen trial on a plateau has neighbours close to it.",
  ]
}
