import { type SettingsBody, typedDte } from '../api/queries/results'
import type { AdjustmentRow, Applied, DayRow, RunDetail, Settings, SpecialSessions } from '../api/types'
import { DTES, WEEKDAYS, type Weekday, paise } from '../builder/draft'
import { counted } from '../format/counts'
import { percentOfPpb, vixText } from '../format/numbers'
import { regimeName } from '../format/regimes'
import { specialChosen } from '../pages/runs/setup'
import type { KeptDays } from './tradeFilters'

const PPB_PER_PERCENT = 10_000_000
const PERCENT_PLACES = 7
const PERCENT_TEXT = /^(\d+)(?:\.(\d{1,7}))?$/
const DATE_TEXT = /^\d{4}-\d{2}-\d{2}$/
const NOT_A_REGIME_FILTER = 'gap'
const SCOPE_TEXT = { every_fill: '', entry_only: ' on entries only', exit_only: ' on exits only' }

export const NO_SETTINGS: Settings = {
  slippage_pct_ppb: null,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}

export interface PanelState {
  slippage: string
  scope: Settings['slippage_scope']
  vixOp: 'off' | 'above' | 'below'
  vixValue: string
  vixAt: 'entry' | 'day_open'
  vixOrigin: string
  dte: number[]
  dteMore: string
  weekdays: Weekday[]
  excluded: string
  regimes: Record<string, string[]>
  special: SpecialSessions
}

export function ppbOf(text: string) {
  const found = PERCENT_TEXT.exec(text.trim())
  if (!found) {
    return null
  }
  const [, whole, fraction = ''] = found
  return Number(whole) * PPB_PER_PERCENT + Number(fraction.padEnd(PERCENT_PLACES, '0'))
}

export function withChoice(view: Pick<AdjustmentRow | Applied, 'settings' | 'special_sessions'>): Settings {
  return { ...view.settings, special_sessions: view.special_sessions ?? 'include' }
}

export function baseSettings({
  base_view: { filters, slippage },
  special_sessions: special,
}: Pick<RunDetail, 'base_view' | 'special_sessions'>): Settings {
  const percent = slippage.pct_of_premium
  return {
    ...NO_SETTINGS,
    special_sessions: special ?? 'include',
    slippage_pct_ppb: percent === null ? null : ppbOf(String(percent)),
    vix: filters.vix,
    dte: filters.dte,
    weekdays: filters.weekdays,
    excluded_dates: filters.excluded_dates ?? null,
  }
}

export function withKept(settings: Settings, kept: KeptDays | null): Settings {
  if (kept === null) {
    return settings
  }
  const excluded = [...(settings.excluded_dates ?? []), ...(kept.excluded_dates ?? [])]
  return {
    ...settings,
    dte: kept.dte ?? settings.dte,
    weekdays: kept.weekdays ?? settings.weekdays,
    excluded_dates: excluded.length > 0 ? [...new Set(excluded)].sort() : null,
  }
}

export function stateOf(settings: Settings): PanelState {
  const { vix, dte, weekdays } = settings
  return {
    slippage: settings.slippage_pct_ppb === null ? '' : percentOfPpb(settings.slippage_pct_ppb),
    scope: settings.slippage_scope,
    vixOp: vix?.op ?? 'off',
    vixValue: vix === null ? '' : vixText(vix.value_x100),
    vixAt: vix?.at ?? 'entry',
    vixOrigin: vix?.origin ?? '',
    dte: dte === null ? [...DTES] : DTES.filter((each) => dte.includes(each)),
    dteMore: (dte ?? []).filter((each) => !DTES.includes(each)).join(', '),
    weekdays: weekdays === null ? [...WEEKDAYS] : WEEKDAYS.filter((each) => weekdays.includes(each)),
    excluded: (settings.excluded_dates ?? []).join(', '),
    regimes: settings.regimes ?? {},
    special: settings.special_sessions ?? 'include',
  }
}

function dateList(text: string) {
  return text
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter((part) => part !== '')
}

function chosenRegimes(regimes: PanelState['regimes']) {
  const kept = Object.entries(regimes).filter(([, labels]) => labels.length > 0)
  return kept.length > 0 ? Object.fromEntries(kept) : null
}

function dteOf(state: PanelState, typed: number[]) {
  const every = state.dte.length === DTES.length && typed.length === 0
  return every ? null : [...new Set([...state.dte, ...typed])].sort((left, right) => left - right)
}

function slippageOf(state: PanelState): SettingsBody {
  const typed = state.slippage.trim()
  return typed === '' ? { slippage_scope: state.scope } : { slippage_scope: state.scope, slippage_pct: typed }
}

function vixOf(state: PanelState, value: number) {
  return { op: state.vixOp as 'above' | 'below', value_x100: value, at: state.vixAt, origin: state.vixOrigin || null }
}

export function settingsOf(state: PanelState, slippageOnly: boolean): SettingsBody | string {
  if (slippageOnly) {
    return slippageOf(state)
  }
  const vix = paise(state.vixValue)
  if (state.vixOp !== 'off' && typeof vix !== 'number') {
    return 'Type India VIX as a number with at most two decimals, e.g. 14.00'
  }
  const typed = typedDte(state.dteMore)
  if (typed === null) {
    return 'Type custom DTE values as whole days, e.g. 7, 12'
  }
  const dates = dateList(state.excluded)
  if (!dates.every((date) => DATE_TEXT.test(date))) {
    return 'Type excluded dates as YYYY-MM-DD, separated by commas'
  }
  return {
    ...slippageOf(state),
    vix: state.vixOp === 'off' || typeof vix !== 'number' ? null : vixOf(state, vix),
    dte: dteOf(state, typed),
    weekdays: state.weekdays.length === WEEKDAYS.length ? null : WEEKDAYS.filter((day) => state.weekdays.includes(day)),
    excluded_dates: dates.length > 0 ? [...dates].sort() : null,
    regimes: chosenRegimes(state.regimes),
    ...specialChosen(state.special),
  }
}

function everyChip<T>(chosen: T[] | null, all: readonly T[]) {
  return chosen !== null && chosen.length === all.length && all.every((each) => chosen.includes(each))
}

function canonical(settings: Settings, slippageOnly: boolean) {
  const { vix, excluded_dates: dates, regimes } = settings
  const dte = everyChip(settings.dte, DTES) ? null : settings.dte
  const weekdays = everyChip(settings.weekdays as Weekday[] | null, WEEKDAYS) ? null : settings.weekdays
  const slippage = [settings.slippage_pct_ppb, settings.slippage_scope]
  const sortedRegimes = Object.entries(regimes ?? {})
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([kind, labels]) => [kind, [...labels].sort()])
  const days = [
    vix && [vix.op, vix.value_x100, vix.at, vix.origin ?? null],
    dte && [...dte].sort((left, right) => left - right),
    weekdays && WEEKDAYS.filter((day) => weekdays.includes(day)),
    dates && [...dates].sort(),
    sortedRegimes,
    settings.special_sessions ?? 'include',
  ]
  return JSON.stringify(slippageOnly ? slippage : [...slippage, ...days])
}

function settingsOfBody(body: SettingsBody): Settings | null {
  const { slippage_pct: typed, ...rest } = body
  const ppb = typed === undefined ? null : ppbOf(typed)
  return typed !== undefined && ppb === null ? null : { ...NO_SETTINGS, ...rest, slippage_pct_ppb: ppb }
}

export function matchOf(
  body: SettingsBody | string,
  base: Settings | null,
  rows: AdjustmentRow[],
  slippageOnly: boolean,
): string | null {
  const asked = typeof body === 'string' ? null : settingsOfBody(body)
  if (asked === null) {
    return null
  }
  const wanted = canonical(asked, slippageOnly)
  if (base !== null && canonical(base, slippageOnly) === wanted) {
    return 'base'
  }
  return rows.find((row) => canonical(withChoice(row), slippageOnly) === wanted)?.adjustment_id ?? null
}

export function regimeChoices(days: Pick<DayRow, 'regime_labels'>[]) {
  const labels = days.flatMap((day) => Object.entries(day.regime_labels))
  const kinds = [...new Set(labels.map(([kind]) => kind))].filter((kind) => kind !== NOT_A_REGIME_FILTER).sort()
  return kinds.map((kind) => {
    const seen = labels.filter(([each]) => each === kind).map(([, label]) => label)
    return [kind, [...new Set(seen)].sort()] as const
  })
}

function vixRuleText(settings: Settings) {
  const { vix } = settings
  if (vix === null) {
    return 'no VIX rule'
  }
  const at = vix.at === 'day_open' ? " at the day's open" : ''
  const from = vix.origin ? ` from ${vix.origin}` : ''
  return `VIX ${vix.op} ${vixText(vix.value_x100)}${at}${from}`
}

function datesText(dates: string[]) {
  return `${counted(dates.length, 'dates')} excluded`
}

export const NO_SPECIAL_SESSION = 'no special session in the run to leave out'

function specialText(settings: Settings, labels: string[]) {
  if (settings.special_sessions !== 'leave_out') {
    return []
  }
  return [labels.includes(NO_SPECIAL_SESSION) ? NO_SPECIAL_SESSION : 'special sessions left out']
}

export function settingsText(settings: Settings, labels: string[] = []) {
  const { slippage_pct_ppb: ppb, slippage_scope: scope, dte, weekdays, excluded_dates: dates, regimes } = settings
  return [
    ppb === null ? 'slippage unset' : `slippage ${percentOfPpb(ppb)}%${SCOPE_TEXT[scope]}`,
    vixRuleText(settings),
    dte === null ? 'every DTE' : `DTE ${dte.join(', ')}`,
    weekdays === null ? 'every weekday' : weekdays.join(', '),
    ...(dates === null ? [] : [datesText(dates)]),
    ...Object.entries(regimes ?? {}).map(([kind, labels]) => `${regimeName(kind)} ${labels.join(', ')}`),
    ...specialText(settings, labels),
  ].join('; ')
}
