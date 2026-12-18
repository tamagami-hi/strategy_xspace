import type { RunDetail } from '../api/types'

const AS_A_RUN = 'run these parameters as a single run'

export const TRIAL_NO_EVENTS = `A sweep's trial keeps no event log; ${AS_A_RUN} to see it.`
export const TRIAL_NOT_LOGGED = "not logged: a sweep's trial keeps no event log"

export function isTrial(detail: Pick<RunDetail, 'sweep_id'>) {
  return Boolean(detail.sweep_id)
}

export function trialNotAnalysed(what: string, canAsk: boolean) {
  const here = canAsk ? ', or ask for it here' : ''
  return `A sweep's trial is not analysed when its sweep ends, so it has no ${what}: ${AS_A_RUN}${here}.`
}
