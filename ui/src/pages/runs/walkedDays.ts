import type { Range } from '../../api/queries/strategies'
import type { CandleDays } from '../../api/types/market'
import type { SetupSpec } from '../../api/types/runs'
import { tradedBy } from './setup'

const HELD_BY = { options: 'chain', futures: 'futures', equity: 'spot' } as const

export function walkedDays(read: CandleDays, spec: SetupSpec, range: Range) {
  const files = tradedBy(spec).map((each) => HELD_BY[each])
  const minutes = read.days.filter((day) => files.every((file) => day[file] !== false)).map((day) => day.date)
  return [...minutes, ...(read.coarse_days ?? [])].filter((date) => date >= range.from && date <= range.to).length
}
