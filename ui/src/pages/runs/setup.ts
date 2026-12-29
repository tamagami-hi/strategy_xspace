import type { Range } from '../../api/queries/strategies'
import type { Catalogue, InstrumentEntry, PlanRow, SpecialSessions } from '../../api/types'
import type { RunFieldsBody, RunFillModel, SetupSpec, Traded } from '../../api/types/runs'
import { paise } from '../../builder/draft'
import type { CandleForm } from './dataChoice'
import type { OwnRange } from './rangeYears'

const CATALOGUE_ORDER: Traded[] = ['options', 'futures', 'equity']
const TRADED_BY = { option: 'options', future: 'futures', equity: 'equity' } as const

export interface RunForm extends CandleForm {
  name: string
  range: (OwnRange & { of: string }) | null
  fillModel: RunFillModel
  fillDelay: string
  capital: string
  benchmark: string
  plan: string
  includeUntrusted: boolean
  specialSessions: SpecialSessions
}

export const EMPTY_FORM: RunForm = {
  name: '',
  range: null,
  data: 'seconds',
  barTimeframe: '',
  candlePath: '',
  candleSlippage: '',
  candleIv: '',
  candleDelta: 'black76',
  candleEntryIv: 'own',
  otherDays: false,
  fillModel: 'next_touch',
  fillDelay: '1',
  capital: '',
  benchmark: '',
  plan: '',
  includeUntrusted: false,
  specialSessions: 'include',
}

export function withPlansKnown(form: RunForm, plans: PlanRow[] | undefined): RunForm {
  if (plans === undefined || form.plan === '' || plans.some((row) => String(row.id) === form.plan)) {
    return form
  }
  return { ...form, plan: '' }
}

export interface Backing {
  instruments: InstrumentEntry[]
  reasons: string[]
  backtestable: boolean
  chainFrom?: string | null
  untrustedDays?: string[]
}

export function tradedBy(spec: SetupSpec): Traded[] {
  const kinds = new Set(spec.legs.map((leg) => TRADED_BY[leg.instrument.type]))
  return CATALOGUE_ORDER.filter((each) => kinds.has(each))
}

export function underlyingOf(spec: SetupSpec) {
  return spec.underlying.type === 'stock'
    ? { kind: 'stock' as const, name: spec.underlying.symbol }
    : { kind: 'index' as const, name: spec.underlying.name }
}

export function daySources(spec: SetupSpec) {
  const { kind, name } = underlyingOf(spec)
  if (kind === 'stock') {
    return ['stocks']
  }
  return tradedBy(spec).map((each) => (each === 'options' ? `index:${name}` : 'index_fno'))
}

export function backing(catalogue: Catalogue | undefined, spec: SetupSpec | undefined): Backing {
  if (catalogue === undefined || spec === undefined) {
    return { instruments: [], reasons: [], backtestable: false }
  }
  const { kind, name } = underlyingOf(spec)
  const entry = catalogue.underlyings.find((each) => each.kind === kind && each.name === name)
  if (entry === undefined) {
    return { instruments: [], reasons: [`the archive holds no ${kind} named ${name}`], backtestable: false }
  }
  const traded = tradedBy(spec)
  const listed = traded.map((each) => entry.instruments.find((instrument) => instrument.instrument === each))
  const instruments = listed.filter((each) => each !== undefined)
  const missing = traded.filter((_, index) => listed[index] === undefined).map((each) => `the archive lists no ${each} of ${name}`)
  const reasons = [...entry.reasons, ...instruments.flatMap((each) => each.reasons ?? [])].map((reason) => reason.message)
  return {
    instruments,
    reasons: [...new Set([...reasons, ...missing])],
    backtestable: missing.length === 0 && instruments.every((each) => each.backtestable === true),
    chainFrom: entry.instruments.find((each) => each.instrument === 'options')?.first_date ?? null,
    untrustedDays: entry.untrusted_days,
  }
}

export function wholeRange(found: Backing): Range | null {
  const firsts = found.instruments.map((each) => each.first_date)
  const lasts = found.instruments.map((each) => each.last_date)
  const known = (dates: (string | null)[]) => dates.filter((date) => date !== null)
  if (firsts.length === 0 || known(firsts).length < firsts.length || known(lasts).length < lasts.length) {
    return null
  }
  return { from: known(firsts).toSorted().at(-1) ?? '', to: known(lasts).toSorted()[0] }
}

export function rangeProblem(range: Range | null) {
  if (range === null || range.from === '' || range.to === '') {
    return 'Choose the first and the last day'
  }
  return range.from > range.to ? 'The first day is after the last' : null
}

export function capitalOf(text: string) {
  const value = paise(text)
  if (value === null) {
    return { paise: null, problem: null }
  }
  return typeof value === 'number' && value > 0
    ? { paise: value, problem: null }
    : { paise: null, problem: 'Capital is a positive number of rupees' }
}

export type TouchModel = 'next_touch' | 'same_touch'
export interface TouchChoice {
  fillModel: TouchModel
  fillDelay: string
}

const OWN_DELAY: Record<TouchModel, string> = { next_touch: '1', same_touch: '0' }

export function isTouch(model: RunFillModel): model is TouchModel {
  return model === 'next_touch' || model === 'same_touch'
}

export function delayOf(form: Pick<RunForm, 'fillModel' | 'fillDelay'>) {
  if (!isTouch(form.fillModel)) {
    return { seconds: null, problem: null }
  }
  const trimmed = form.fillDelay.trim()
  const seconds = Number(trimmed)
  return /^\d+$/.test(trimmed) && Number.isSafeInteger(seconds) && seconds <= 2_147_483_647
    ? { seconds, problem: null }
    : { seconds: null, problem: 'The fill delay is a whole number of seconds, 0 or more' }
}

export function touchAfter(text: string): TouchChoice {
  return { fillDelay: text, fillModel: text.trim() === '0' ? 'same_touch' : 'next_touch' }
}

export function modelChosen<M extends RunFillModel>(model: M, fillDelay: string) {
  return { fillModel: model, fillDelay: isTouch(model) ? OWN_DELAY[model] : fillDelay }
}

export function benchmarkOf(text: string) {
  const trimmed = text.trim()
  const value = Number(trimmed)
  if (trimmed === '') {
    return { value: null, problem: null }
  }
  return Number.isFinite(value) ? { value, problem: null } : { value: null, problem: 'The benchmark is a number, such as 1.5' }
}

export function specialChosen(choice: SpecialSessions) {
  return choice === 'leave_out' ? { special_sessions: choice } : {}
}

export function fieldsOf(form: RunForm, range: Range, capital: number | null): RunFieldsBody {
  return {
    date_from: range.from,
    date_to: range.to,
    data_mode: 'per_second',
    bar_timeframe: null,
    fill_model: form.fillModel,
    fill_delay_seconds: delayOf(form).seconds,
    capital_paise: capital,
    brokerage_plan_id: form.plan === '' ? null : Number(form.plan),
    include_untrusted_days: form.includeUntrusted,
    ...specialChosen(form.specialSessions),
  }
}

export function needsDteAnswer(spec: SetupSpec | undefined) {
  if (spec === undefined || spec.filters.dte === null || spec.legs.length === 0) {
    return false
  }
  return spec.legs.every((leg) => leg.instrument.type === 'equity')
}
