import type { Range } from '../../api/queries/strategies'
import type { CandleDays } from '../../api/types/market'
import type { SetupSpec } from '../../api/types/runs'
import { tradedBy } from './setup'

const HELD_BY = { options: 'chain', futures: 'futures', equity: 'spot' } as const

export function walkedDates(read: CandleDays, spec: SetupSpec) {
  const files = tradedBy(spec).map((each) => HELD_BY[each])
  const minutes = read.days.filter((day) => files.every((file) => day[file] !== false)).map((day) => day.date)
  return [...minutes, ...(read.coarse_days ?? [])]
}

export function chainDates(read: CandleDays): string[] {
  return [...read.days.filter((day) => day.chain === true).map((day) => day.date), ...(read.coarse_days ?? [])]
}

export function runnableDates(read: CandleDays, spec: SetupSpec): string[] {
  const from = tradedBy(spec).map((each) => read.runs_from?.[each])
  const last = walkedDates(read, spec).toSorted().at(-1) ?? ''
  const runs = (date: string) => date <= last && from.every((first) => first === undefined || (first !== null && first <= date))
  return chainDates(read).filter(runs)
}

export function walkedDays(read: CandleDays, spec: SetupSpec, range: Range) {
  return walkedDates(read, spec).filter((date) => date >= range.from && date <= range.to).length
}
