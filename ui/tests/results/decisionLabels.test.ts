import { describe, expect, it } from 'vitest'
import {
  drawnName,
  figureLine,
  figureTitle,
  groupAbout,
  groupOfFigure,
  groupOfItem,
  itemLabel,
  itemPlace,
  shownIn,
} from '../../src/results/analysisLabels'
import { methodText, valueText } from '../../src/results/analysisValues'
import { tableTitle } from '../../src/results/tableLabels'
import { BREAKDOWN_CHARTS, SECTION_CHARTS, placedInTabs } from '../../src/results/decisionCharts'

const ITEMS: [key: string, group: string][] = [
  ['entry.positions', 'Entry and expiry'],
  ['entry.dte0_less_dte1', 'Entry and expiry'],
  ['filters.vix_percentile', 'Filters and day types'],
  ['filters.iv_percentile', 'Filters and day types'],
  ['filters.gap_size', 'Filters and day types'],
  ['filters.day_shape', 'Describe the day'],
  ['filters.iv_minus_realised', 'Describe the day'],
  ['described.day_shape', 'Describe the day'],
  ['described.iv_minus_realised', 'Describe the day'],
  ['events.event_day', 'Filters and day types'],
  ['events.kind', 'Filters and day types'],
  ['exits.mae_share', 'Stops, targets and premium'],
  ['exits.mfe_share', 'Stops, targets and premium'],
  ['exits.premium_captured', 'Stops, targets and premium'],
  ['exits.mtm_path', 'Stops, targets and premium'],
  ['exits.stop_in_sample', 'Stops, targets and premium'],
  ['exits.stop_split_half', 'Stops, targets and premium'],
  ['exits.target_in_sample', 'Stops, targets and premium'],
  ['exits.target_split_half', 'Stops, targets and premium'],
  ['triggers.re_entries', 'Triggers and costs'],
  ['triggers.re_entry_net_pnl', 'Triggers and costs'],
  ['triggers.adjustments', 'Triggers and costs'],
  ['triggers.adjustment_net_pnl', 'Triggers and costs'],
  ['holding.over_holding_on', 'Triggers and costs'],
  ['cost_sensitivity.net_pnl_at_0pct', 'Triggers and costs'],
  ['cost_sensitivity.net_pnl_at_0_5pct', 'Triggers and costs'],
  ['cost_sensitivity.net_pnl_at_1pct', 'Triggers and costs'],
  ['cost_sensitivity.net_pnl_at_2pct', 'Triggers and costs'],
  ['tail.worst_day', 'Tail and margin'],
  ['tail.worst_intraday_on_margin', 'Tail and margin'],
  ['tail.return_on_margin', 'Tail and margin'],
  ['walk_forward.net_pnl', 'Walk-forward'],
  ['walk_forward.max_drawdown', 'Walk-forward'],
  ['walk_forward.plateau', 'Walk-forward'],
  ['walk_forward.efficiency', 'Walk-forward'],
]

const FIGURES: [name: string, group: string][] = [
  ['entry_time', 'Entry and expiry'],
  ['entry_dte', 'Entry and expiry'],
  ['filters_vix_percentile', 'Filters and day types'],
  ['filters_gap_size', 'Filters and day types'],
  ['events_event_day', 'Filters and day types'],
  ['events_kind', 'Filters and day types'],
  ['described_day_shape', 'Describe the day'],
  ['described_iv_minus_realised', 'Describe the day'],
  ['exits_stop_sweep', 'Stops, targets and premium'],
  ['exits_target_sweep', 'Stops, targets and premium'],
  ['exits_mae', 'Stops, targets and premium'],
  ['exits_premium_captured', 'Stops, targets and premium'],
  ['exits_mtm_path', 'Stops, targets and premium'],
  ['triggers_exit_reason', 'Triggers and costs'],
  ['triggers_re_entry', 'Triggers and costs'],
  ['triggers_adjustment', 'Triggers and costs'],
  ['cost_sensitivity', 'Triggers and costs'],
]

const STORED_FIGURES: [name: string, group: string, newer: string][] = [
  ['filters_iv_percentile', 'Filters and day types', 'filters_vix_percentile'],
  ['filters_day_shape', 'Describe the day', 'described_day_shape'],
  ['filters_iv_minus_realised', 'Describe the day', 'described_iv_minus_realised'],
]

describe("the decision analyses' numbers and figures", () => {
  it.each(ITEMS)('names %s in words and puts it in %s', (key, group) => {
    expect(itemLabel(key)).not.toBe(key)
    expect(groupOfItem(key)).toBe(group)
  })

  it.each(FIGURES)('titles %s, says what it shows and puts it in %s', (name, group) => {
    expect(figureTitle(name)).not.toBe(name)
    expect(figureLine(name)).not.toBeNull()
    expect(groupOfFigure(name)).toBe(group)
  })

  it("keeps a stored report's walk-forward efficiency after the plateau, out of the walk-forward's headline", () => {
    expect(itemPlace('walk_forward.net_pnl')).toBeLessThan(itemPlace('walk_forward.plateau'))
    expect(itemPlace('walk_forward.plateau')).toBeLessThan(itemPlace('walk_forward.efficiency'))
  })

  it("names each adjustment against holding on, its table and its group's line", () => {
    expect(itemLabel('holding.over_holding_on')).toBe('Each adjustment over holding on, mean')
    expect(tableTitle('holding')).toContain('holding the stopped leg')
    expect(groupAbout('Triggers and costs')).toContain('holding the stopped leg')
  })

  it('titles the window table as holding each window\'s efficiency', () => {
    expect(tableTitle('walk_forward')).toBe('Walk-forward windows, each with its efficiency')
  })

  it('reads a ratio of the plateau as a share, and an unknown margin figure with its reason', () => {
    expect(valueText('walk_forward.plateau', { value: 0.84, n: 2, unit: 'ratio' })).toBe('84%')
    const reason = 'margin is read only by the margin analysis'
    expect(valueText('tail.return_on_margin', { value: null, n: 0, unit: 'fraction', params: { reason } })).toBe(
      `unknown: ${reason}`,
    )
  })

  it('reads IV less realised in quarters of its percentile, as the IV percentile is', () => {
    for (const name of ['described_iv_minus_realised', 'filters_iv_minus_realised']) {
      expect(figureLine(name)).toContain('in quarters of its percentile')
      expect(figureLine(name)).not.toContain('thirds')
    }
  })

  it.each(STORED_FIGURES)("keeps a stored report's %s in %s, drawn where %s is", (name, group, newer) => {
    expect(figureTitle(name)).not.toBe(name)
    expect(groupOfFigure(name)).toBe(group)
    expect(placedInTabs(name)).toBe(true)
    expect(drawnName(newer, [name])).toBe(name)
    expect(drawnName(newer, [newer])).toBe(newer)
    expect(drawnName(newer, [])).toBe(newer)
  })

  it('says the filters group holds what is known at entry, and the described day what is known after', () => {
    expect(groupAbout('Filters and day types')).toContain('known at entry')
    expect(groupAbout('Filters and day types')).not.toContain('shape')
    expect(groupAbout('Filters and day types')).toContain('India VIX percentile at entry')
    expect(groupAbout('Describe the day')).toContain('cannot filter an entry')
    expect(tableTitle('described')).toBe('P&L per position by the shape of the day and IV less realised')
  })

  it('reads the VIX percentile at entry, and a stored report\'s IV percentile at the open as it was', () => {
    expect(itemLabel('filters.vix_percentile')).toBe('Positions by India VIX percentile at entry')
    expect(figureLine('filters_vix_percentile')).toContain('no expiry-day pattern')
    expect(itemLabel('filters.iv_percentile')).toBe('Positions by opening IV percentile')
    expect(tableTitle('filters')).toBe('P&L per position by India VIX percentile at entry and opening gap')
  })

  it("names the days the event calendar does not cover beside the event-day counts", () => {
    const unknown = '1 of 2 positions entered on a day the event calendar does not cover: no event lists it and no span holds it'
    const item = { value: 1, n: 2, unit: 'positions', method: 'm', params: { unknown } }
    expect(methodText(item, 'events.event_day')).toBe(`m; ${unknown}`)
    expect(tableTitle('events')).toBe('P&L per position on event days and by kind of event')
    expect(figureLine('events_kind')).toContain('counts in each')
  })

  it('labels each slippage level and its chart with the charges as run', () => {
    const levels = ITEMS.map(([key]) => key).filter((key) => key.startsWith('cost_sensitivity.'))
    expect(levels).toHaveLength(4)
    expect(levels.filter((key) => !itemLabel(key).endsWith(', charges as run'))).toEqual([])
    expect(figureTitle('cost_sensitivity')).toContain('charges as run')
    expect(tableTitle('cost_sensitivity')).toContain('charges as run')
  })

  it('names the minute path, its table and how many positions it reads', () => {
    expect(itemLabel('exits.mtm_path')).toBe('Positions with a minute path of their open P&L')
    expect(tableTitle('exits_mtm_path')).toBe('Mean open P&L by minute from the entry, of the positions still open')
    expect(figureLine('exits_mtm_path')).toContain('as executed')
    expect(figureLine('exits_mtm_path')).toContain('only those that lasted')
    expect(figureLine('exits_mtm_path')).toContain('sides opened at one second are one path')
  })

  it('lists each best exit in sample just before its split-half pick, with the reading that names the level', () => {
    expect(itemPlace('exits.stop_in_sample')).toBe(itemPlace('exits.stop_split_half') - 1)
    expect(itemPlace('exits.target_in_sample')).toBe(itemPlace('exits.target_split_half') - 1)
    const reading = 'picked at 30% of the credit on the first 2 of 4 days (2 positions), scored on the other 2 (2)'
    const item = { value: -21_000, n: 4, unit: 'paise', method: 'm', params: { reading, counted: 'positions' } }
    expect(valueText('exits.stop_split_half', item)).toBe('-₹210.00')
    expect(methodText(item, 'exits.stop_split_half')).toBe(`m; ${reading}; counted by position`)
    expect(figureLine('exits_stop_sweep')).toContain('the best of the levels some position reached is marked')
    expect(figureLine('exits_target_sweep')).toContain('none when no level fired')
  })

  it('says each mean bar chart of positions or legs has its interval clustered by day', () => {
    for (const name of ['charts_leg_mean', 'entry_time', 'entry_dte']) {
      expect(figureLine(name)).toContain('with its 95% interval clustered by day')
    }
  })

  it('breaks positions down by side, sold or bought, time held and weekday in the Breakdowns tab', () => {
    const names = ['charts_book_mean', 'charts_direction_mean', 'charts_holding_mean', 'charts_weekday_mean']
    for (const name of names) {
      expect(BREAKDOWN_CHARTS).toContain(name)
      expect(figureLine(name)).toContain('with its 95% interval clustered by day')
    }
    expect(figureLine('charts_holding_mean')).toContain('known only at the exit')
    expect(shownIn('charts_book_mean', [])).toBe(false)
    expect(shownIn('charts_book_mean', ['charts_book_mean'])).toBe(true)
    expect(shownIn('charts_weekday_mean', [])).toBe(true)
  })

  it("names a strategy's adjustments apart from an adjustment of the result, each by its added legs' net P&L", () => {
    expect(itemLabel('triggers.adjustments')).toBe('Adjustments, each a stop or target that opened lazy legs')
    expect(itemLabel('triggers.adjustment_net_pnl')).toBe("The added legs' net P&L per adjustment, mean")
    expect(figureLine('triggers_adjustment')).toContain('lazy legs')
    expect(figureLine('triggers_adjustment')).not.toContain('holding on')
    expect(BREAKDOWN_CHARTS).toContain('triggers_adjustment')
    expect(tableTitle('triggers')).toBe('P&L per leg by exit rule, re-entry and adjustment')
    expect(valueText('triggers.adjustments', { value: 1, n: 2, unit: 'adjustments' })).toBe('1 adjustment')
    expect(valueText('triggers.adjustments', { value: 3, n: 4, unit: 'adjustments' })).toBe('3 adjustments')
  })

  it('titles each window of the plateau map by its window', () => {
    expect(figureTitle('walk_forward_plateau_3')).toBe('The objective over the grid in sample, window 3')
    expect(figureLine('walk_forward_plateau_3')).not.toBeNull()
    expect(groupOfFigure('walk_forward_plateau_3')).toBe('Walk-forward')
  })
})

describe("the decision figures' tabs", () => {
  it('places every decision figure in one category tab, and only once', () => {
    const placed = [...BREAKDOWN_CHARTS, ...Object.values(SECTION_CHARTS).flat()]
    expect(new Set(placed).size).toBe(placed.length)
    expect(FIGURES.map(([name]) => name).filter((name) => !placed.includes(name))).toEqual([])
  })

  it('leaves out of the statistics only the figures a tab shows', () => {
    expect(placedInTabs('exits_stop_sweep')).toBe(true)
    expect(placedInTabs('charts_costs')).toBe(true)
    expect(placedInTabs('conditional_gap')).toBe(false)
  })
})
