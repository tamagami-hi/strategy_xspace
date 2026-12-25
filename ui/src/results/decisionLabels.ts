export const DECISION_GROUPS = [
  {
    name: 'Entry and expiry',
    about: 'The average trade by the time of entry, and the expiry day against the day before it.',
    analyses: ['entry'],
  },
  {
    name: 'Filters and day types',
    about:
      'The average trade by what is known at entry: India VIX, the opening gap and the events of the day.',
    analyses: ['filters', 'events'],
  },
  {
    name: 'Describe the day',
    about:
      'The average trade by the shape of the day and by the volatility that came. Both are known only afterwards, so they explain a result and cannot filter an entry.',
    analyses: ['described'],
  },
  {
    name: 'Stops, targets and premium',
    about:
      'How far trades went against you and for you, what another stop or target would have made, and how much of the premium was kept.',
    analyses: ['exits'],
  },
  {
    name: 'Triggers and costs',
    about:
      'What each exit rule, re-entry and adjustment made after costs, each adjustment against holding on, and the profit at other slippage percentages.',
    analyses: ['triggers', 'holding', 'cost_sensitivity'],
  },
  {
    name: 'Tail and margin',
    about: 'The worst days with the market of that day, and the worst open loss against the margin held.',
    analyses: ['tail'],
  },
  {
    name: 'Walk-forward',
    about: 'The days not used to choose the settings, put together, and whether nearby settings did as well.',
    analyses: ['walk_forward'],
  },
] as const

export const DECISION_ITEMS: Record<string, string> = {
  'entry.positions': 'Trades counted',
  'entry.dte0_less_dte1': 'Expiry day less the day before, the average trade',
  'filters.vix_percentile': 'Trades placed by India VIX at entry',
  'filters.iv_percentile': 'Trades placed by option volatility at the open',
  'filters.gap_size': 'Trades placed by opening gap',
  'filters.day_shape': 'Trades placed by the shape of the day',
  'filters.iv_minus_realised': 'Trades placed by volatility sold less volatility that came',
  'described.day_shape': 'Trades placed by the shape of the day',
  'described.iv_minus_realised': 'Trades placed by volatility sold less volatility that came',
  'events.event_day': 'Trades on a day the event calendar covers',
  'events.kind': 'Trades on a day the calendar lists an event',
  'exits.mae_share': 'The middle trade’s worst open loss, share of the premium taken in',
  'exits.mfe_share': 'The middle trade’s best open profit, share of the premium taken in',
  'exits.premium_captured': 'Premium kept by the average trade',
  'exits.mtm_path': 'Trades with a minute by minute path',
  'exits.stop_in_sample': 'Best extra stop, change in net profit on the same trades',
  'exits.stop_split_half': 'Stop picked on the first half, change in net profit on the second',
  'exits.target_in_sample': 'Best extra target, change in net profit on the same trades',
  'exits.target_split_half': 'Target picked on the first half, change in net profit on the second',
  'triggers.re_entries': 'Legs entered again',
  'triggers.re_entry_net_pnl': 'What an average re-entered leg made',
  'triggers.adjustments': 'Adjustments, each a stop or target that opened lazy legs',
  'triggers.adjustment_net_pnl': 'What the legs added by an average adjustment made',
  'holding.over_holding_on': 'An average adjustment against holding on',
  'cost_sensitivity.net_pnl_at_0pct': 'Net profit at 0% slippage',
  'cost_sensitivity.net_pnl_at_0_5pct': 'Net profit at 0.5% slippage',
  'cost_sensitivity.net_pnl_at_1pct': 'Net profit at 1% slippage',
  'cost_sensitivity.net_pnl_at_2pct': 'Net profit at 2% slippage',
  'tail.worst_day': 'Worst day',
  'tail.worst_intraday_on_margin': 'Worst open loss, share of the margin held',
  'tail.return_on_margin': 'What an average day made on the margin held',
  'walk_forward.net_pnl': 'Net profit on days not used to choose',
  'walk_forward.max_drawdown': 'Biggest fall on days not used to choose',
  'walk_forward.plateau': 'How the neighbours of the chosen settings did against them, the middle window',
  'walk_forward.efficiency': 'Walk-forward efficiency, a note on short windows',
}

export const DECISION_FIGURES: Record<string, readonly [title: string, line: string]> = {
  entry_time: ['By time of entry, the average trade', 'The average trade by its time of entry, in steps of five minutes, with its likely range (95%, a day’s trades counted together).'],
  entry_dte: ['By days to expiry, the average trade', 'The average trade by its days to expiry at entry, with its likely range (95%, a day’s trades counted together).'],
  filters_vix_percentile: [
    'By India VIX at entry',
    'The average trade by where India VIX stood at its entry against the days before, in quarters. India VIX looks 30 days ahead, so it carries no expiry-day pattern.',
  ],
  filters_iv_percentile: ['By option volatility at the open', 'The average trade by where the option volatility stood at the open against the days before.'],
  filters_gap_size: ['By opening gap', 'The average trade by how far the index opened from the last close, in thirds.'],
  filters_day_shape: ['By the shape of the day', 'The average trade on days that stayed in a range, trended or were in between. It is known only at the close, so it is no filter.'],
  filters_iv_minus_realised: [
    'By volatility sold less volatility that came',
    'The average trade by how much dearer the volatility sold was than what came while it was held, in quarters against the days before. It is known only at the exit, so it is no filter.',
  ],
  described_day_shape: ['By the shape of the day', 'The average trade on days that stayed in a range, trended or were in between. It is known only at the close, so it is no filter.'],
  described_iv_minus_realised: [
    'By volatility sold less volatility that came',
    'The average trade by how much dearer the volatility sold was than what came while it was held, in quarters against the days before. It is known only at the exit, so it is no filter.',
  ],
  events_event_day: ['On event days and other days', 'The average trade on days your event calendar lists an event, and on the days it covers with none.'],
  events_kind: ['By kind of event', 'The average trade by each kind of event on its day; a trade on a day with two kinds counts in each.'],
  exits_stop_sweep: [
    'What another stop would have made',
    'The net profit had every trade been closed once its open loss reached each share of the premium taken in, filled there less the slippage percentage. The best level that some trade reached is marked, and none when no trade reached one; it was chosen on these same trades.',
  ],
  exits_target_sweep: [
    'What another target would have made',
    'The net profit had every trade been closed once its open profit reached each share of the premium taken in, filled there less the slippage percentage. The best level that some trade reached is marked, and none when no trade reached one; it was chosen on these same trades.',
  ],
  exits_mae: ['How far trades went against you', 'How many trades reached each open loss, as a share of the premium taken in.'],
  exits_premium_captured: ['How much of the premium was kept', 'How many trades kept each share of the premium they took in, before costs.'],
  exits_mtm_path: [
    'The path of an average trade',
    'The average open profit at each minute after the entry, of the trades still open then, so later minutes show only those that lasted. Before costs and as executed, with its likely range (95%, a day’s trades counted together). A per-side strategy’s sides opened at one second are one path, and a trade open beside another is left out.',
  ],
  triggers_exit_reason: ['By how it closed', 'What an average leg made by the rule that closed it, after costs.'],
  triggers_re_entry: ['First entries against re-entries', 'What an average leg made on its first entry and on each re-entry, after costs.'],
  triggers_adjustment: [
    'By adjustment',
    'What an average leg added by a stop or a target made, by the rule that opened it (the lazy legs), after costs. What the closed leg would have made is not counted.',
  ],
  cost_sensitivity: ['The profit at other slippage percentages', 'The net profit at 0, 0.5, 1 and 2% slippage, with the charges as run.'],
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
    `How each setting did, window ${window}`,
    'What each setting tried scored on the days used to choose. A choice worth trusting has neighbours that did nearly as well.',
  ]
}
