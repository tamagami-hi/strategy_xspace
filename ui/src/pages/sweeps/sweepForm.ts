import type { InstrumentEntry } from '../../api/types'
import type { SetupSpec } from '../../api/types/runs'
import type { SearchFields, SweepSearch } from '../../api/types/sweeps'
import { counted } from '../../format/counts'
import type { Plan } from './parameters'

const LARGEST_SEED = 2n ** 64n - 1n
const BTST_HOLD = 1
const NOTHING_TO_PURGE = 'No position outlives a session, so nothing is purged'

export interface SweepForm {
  search: SweepSearch
  samples: string
  seed: string
  objective: string
  walkForward: boolean
  inSample: string
  outOfSample: string
  stepDays: string
  windows: 'anchored' | 'rolling' | null
  cpcvGroups: string
}

export const EMPTY_SWEEP: SweepForm = {
  search: 'grid',
  samples: '',
  seed: '',
  objective: '',
  walkForward: false,
  inSample: '',
  outOfSample: '',
  stepDays: '',
  windows: null,
  cpcvGroups: '',
}

function whole(text: string) {
  return /^[1-9]\d*$/.test(text.trim()) ? Number(text) : null
}

export function embargoOf(type: SetupSpec['strategy_type']) {
  if (type.type !== 'positional') {
    return type.type === 'btst' ? BTST_HOLD : 0
  }
  const held = typeof type.entry_dte === 'number' && typeof type.exit_dte === 'number' ? type.entry_dte - type.exit_dte : -1
  return held < 0 ? null : held
}

export function embargoNote(embargo: number | null) {
  if (embargo === 0) {
    return NOTHING_TO_PURGE
  }
  const length = embargo === null ? 'the longest hold of any trial' : counted(embargo, 'sessions')
  return `Everything entered at or after the first spanning trade's decision is held out, companion legs and later trades too, even those closed inside the in-sample, and an embargo of ${length} follows`
}

export function usableDays(instruments: InstrumentEntry[], includeUntrusted: boolean) {
  const days = instruments.map((each) => (includeUntrusted ? each.days : (each.trusted_days ?? each.days)))
  return days.length === 0 ? null : Math.min(...days)
}

export function windowCount(form: SweepForm, days: number | null, embargo: number | null) {
  const [inSample, outOfSample, step] = [whole(form.inSample), whole(form.outOfSample), whole(form.stepDays)]
  if (inSample === null || outOfSample === null || step === null || days === null || embargo === null) {
    return null
  }
  const room = days - inSample - embargo - outOfSample
  return room < 0 ? 0 : Math.floor(room / step) + 1
}

export function trialText(form: SweepForm, plan: Plan, days: number | null, embargo: number | null) {
  const samples = form.search === 'random' ? whole(form.samples) : null
  if (form.search === 'random' && samples === null) {
    return `${counted(plan.grid, 'combinations')} to draw from`
  }
  const each = samples ?? plan.grid
  if (!form.walkForward) {
    return samples === null ? counted(each, 'trials') : `${counted(samples, 'trials')}, drawn from ${counted(plan.grid, 'combinations')}`
  }
  const windows = windowCount(form, days, embargo)
  if (!windows) {
    return `${counted(each, 'trials')} in each window`
  }
  const total = counted(windows * (each + 1), 'trials')
  return `${counted(each, 'trials')} in each of ${counted(windows, 'windows')}, each best run once out of sample: ${total}`
}

function seedProblem(text: string) {
  const seed = text.trim()
  if (seed === '') {
    return []
  }
  return /^\d+$/.test(seed) && BigInt(seed) <= LARGEST_SEED ? [] : ['The seed is a whole number below 2^64']
}

function randomProblems(form: SweepForm, plan: Plan) {
  if (form.search !== 'random') {
    return []
  }
  const samples = whole(form.samples)
  const fits = samples !== null && samples <= plan.grid
  return [...(fits ? [] : [`Samples is a whole number from 1 to ${plan.grid}`]), ...seedProblem(form.seed)]
}

export function parameterProblems(plan: Plan): string[] {
  return plan.varies ? [] : ['No parameter takes more than one value, so there is nothing to sweep']
}

export function searchProblems(form: SweepForm, plan: Plan): string[] {
  return [...(form.objective === '' ? ['Choose an objective'] : []), ...randomProblems(form, plan)]
}

const MOST_GROUPS = 20

function cpcvProblem(text: string, days: number | null) {
  if (text.trim() === '') {
    return []
  }
  const groups = whole(text)
  const fits = groups !== null && groups % 2 === 0 && groups <= Math.min(days ?? MOST_GROUPS, MOST_GROUPS)
  return fits ? [] : [`The groups for PBO and CPCV are an even number no larger than the days or ${MOST_GROUPS}`]
}

function noWindowText(form: SweepForm, days: number | null, embargo: number | null) {
  const span = (whole(form.inSample) ?? 0) + (whole(form.outOfSample) ?? 0) + (embargo ?? 0)
  const held = embargo ? `, its embargo of ${embargo} among them` : ''
  const hold = days === 1 ? 'holds' : 'hold'
  return `The ${counted(days, 'days')} of the range ${hold} no window of ${counted(span, 'days')}${held}`
}

export function windowProblems(form: SweepForm, days: number | null, embargo: number | null): string[] {
  if (!form.walkForward) {
    return []
  }
  const sizes = [
    [form.inSample, 'The in-sample days are a positive whole number'],
    [form.outOfSample, 'The out-of-sample days are a positive whole number'],
    [form.stepDays, 'The step days are a positive whole number'],
  ] as const
  return [
    ...sizes.filter(([text]) => whole(text) === null).map(([, problem]) => problem),
    ...(form.windows === null ? ['Choose anchored or rolling'] : []),
    ...(windowCount(form, days, embargo) === 0 ? [noWindowText(form, days, embargo)] : []),
    ...cpcvProblem(form.cpcvGroups, days),
  ]
}

export function sweepProblems(form: SweepForm, plan: Plan, days: number | null, embargo: number | null) {
  return [...parameterProblems(plan), ...searchProblems(form, plan), ...windowProblems(form, days, embargo)]
}

function randomFields(form: SweepForm) {
  const seed = form.seed.trim()
  return { samples: whole(form.samples) ?? 0, ...(seed === '' ? {} : { seed }) }
}

function walkForwardFields(form: SweepForm) {
  const groups = whole(form.cpcvGroups)
  return {
    split: {
      in_sample_days: whole(form.inSample) ?? 0,
      out_of_sample_days: whole(form.outOfSample) ?? 0,
      anchored: form.windows === 'anchored',
      step_days: whole(form.stepDays) ?? 0,
    },
    ...(groups === null ? {} : { cpcv_groups: groups }),
  }
}

export function searchFields(form: SweepForm): SearchFields {
  return {
    kind: form.search,
    objective: form.objective,
    ...(form.search === 'random' ? randomFields(form) : {}),
    ...(form.walkForward ? walkForwardFields(form) : {}),
  }
}
