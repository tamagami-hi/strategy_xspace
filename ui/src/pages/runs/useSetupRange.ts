import { useCatalogue } from '../../api/queries/runs'
import type { Range } from '../../api/queries/strategies'
import type { Catalogue } from '../../api/types'
import type { SetupSpec } from '../../api/types/runs'
import { chosenData, dataOffer, fillsOther, offerOver } from './dataChoice'
import { isHybrid, sidesRanged, sidesRead } from './dataGroups'
import { defaultRange, isOpen, rangeOver } from './rangeYears'
import { type RunForm, backing, rangeProblem, underlyingOf, wholeRange } from './setup'
import { useRangeDays } from './useRangeDays'

interface Asked {
  spec: SetupSpec | undefined
  form: RunForm
  everything: Catalogue | undefined
  withBoth: boolean
  timeframe: string
}

export function ownOf(form: RunForm, spec: SetupSpec | undefined): RunForm['range'] {
  return form.range !== null && spec !== undefined && form.range.of === underlyingOf(spec).name ? form.range : null
}

export function useSetupRange({ spec, form, everything, withBoth, timeframe }: Asked) {
  const own = ownOf(form, spec)
  const open = isOpen(own)
  const whole = backing(everything, spec)
  const archive = wholeRange(whole)
  const wholeOffer = dataOffer(everything, spec, whole)
  const typed = open ? null : rangeOver(own, null)
  const overTyped = useCatalogue(rangeProblem(typed) === null ? typed : null, form.includeUntrusted)
  const judgedFirst = open || overTyped.data === undefined ? wholeOffer : dataOffer(overTyped.data, spec, backing(overTyped.data, spec))
  const data = chosenData(form.data, judgedFirst, withBoth) ?? chosenData(form.data, wholeOffer, withBoth)
  const hybrid = isHybrid(data, fillsOther(judgedFirst, spec), form.otherDays)
  const sides = sidesRanged(data, hybrid)
  const days = useRangeDays({ spec, archive, sides, timeframe })
  const waiting = open && days.waiting
  const byDefault = defaultRange(days.offered, days.weeklyStart, archive)
  const range: Range | null = rangeOver(own, own !== null && waiting ? null : byDefault)
  const problem = rangeProblem(range)
  const asked = useCatalogue(problem === null ? range : null, form.includeUntrusted)
  const found = backing(asked.data, spec)
  const settling = open && (range === null || waiting || asked.isPlaceholderData)
  const judged = settling ? wholeOffer : dataOffer(asked.data, spec, found)
  const offer = own === null ? offerOver(judged, wholeOffer, sidesRead(data, hybrid)) : judged
  return { own, days, sides, waiting, settling, byDefault, range, problem, asked, found, offer }
}
