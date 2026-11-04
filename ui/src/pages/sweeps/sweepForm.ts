import type { InstrumentEntry } from '../../api/types'
import type { SearchFields, SweepSearch } from '../../api/types/sweeps'
import type { Plan } from './parameters'

const LARGEST_SEED = 2n ** 64n - 1n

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

function counted(count: number, name: string) {
  return `${count} ${name}${count === 1 ? '' : 's'}`
}

export function usableDays(instruments: InstrumentEntry[], includeUntrusted: boolean) {
  const days = instruments.map((each) => (includeUntrusted ? each.days : (each.trusted_days ?? each.days)))
  return days.length === 0 ? null : Math.min(...days)
}

export function windowCount(form: SweepForm, days: number | null) {
  const [inSample, outOfSample, step] = [whole(form.inSample), whole(form.outOfSample), whole(form.stepDays)]
  if (inSample === null || outOfSample === null || step === null || days === null) {
    return null
  }
  const room = days - inSample - outOfSample
  return room < 0 ? 0 : Math.floor(room / step) + 1
}

export function trialText(form: SweepForm, plan: Plan, days: number | null) {
  const samples = form.search === 'random' ? whole(form.samples) : null
  if (form.search === 'random' && samples === null) {
    return `${plan.grid} combinations to draw from`
  }
  const each = samples ?? plan.grid
  if (!form.walkForward) {
    return samples === null ? counted(each, 'trial') : `${counted(samples, 'trial')}, drawn from ${plan.grid} combinations`
  }
  const windows = windowCount(form, days)
  if (!windows) {
    return `${counted(each, 'trial')} in each window`
  }
  const total = counted(windows * (each + 1), 'trial')
  return `${counted(each, 'trial')} in each of ${counted(windows, 'window')}, each best run once out of sample: ${total}`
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

const MOST_GROUPS = 20

function cpcvProblem(text: string, days: number | null) {
  if (text.trim() === '') {
    return []
  }
  const groups = whole(text)
  const fits = groups !== null && groups % 2 === 0 && groups <= Math.min(days ?? MOST_GROUPS, MOST_GROUPS)
  return fits ? [] : [`The groups for PBO and CPCV are an even number no larger than the days or ${MOST_GROUPS}`]
}

function windowProblems(form: SweepForm, days: number | null) {
  if (!form.walkForward) {
    return []
  }
  const sizes = [
    [form.inSample, 'The in-sample days are a positive whole number'],
    [form.outOfSample, 'The out-of-sample days are a positive whole number'],
    [form.stepDays, 'The step days are a positive whole number'],
  ] as const
  const span = (whole(form.inSample) ?? 0) + (whole(form.outOfSample) ?? 0)
  return [
    ...sizes.filter(([text]) => whole(text) === null).map(([, problem]) => problem),
    ...(form.windows === null ? ['Choose anchored or rolling'] : []),
    ...(windowCount(form, days) === 0 ? [`The ${days} days of the range hold no window of ${span} days`] : []),
    ...cpcvProblem(form.cpcvGroups, days),
  ]
}

export function sweepProblems(form: SweepForm, plan: Plan, days: number | null) {
  return [
    ...(plan.varies ? [] : ['No parameter takes more than one value, so there is nothing to sweep']),
    ...(form.objective === '' ? ['Choose an objective'] : []),
    ...randomProblems(form, plan),
    ...windowProblems(form, days),
  ]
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
