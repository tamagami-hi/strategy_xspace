import type { ComparedPair, Comparison } from '../api/types/analyses'

export const MIN_SHARED_DAYS = 5

type Series = (number | null)[]

function mean(values: number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length
}

export function correlation(left: Series, right: Series) {
  const shared = left.flatMap((value, at) => {
    const other = right[at]
    return value === null || other === null || other === undefined ? [] : [[value, other] as const]
  })
  const n = shared.length
  if (n < MIN_SHARED_DAYS) {
    return { value: null, n }
  }
  const leftMean = mean(shared.map(([value]) => value))
  const rightMean = mean(shared.map(([, value]) => value))
  const sum = (term: (pair: readonly [number, number]) => number) =>
    shared.reduce((total, pair) => total + term(pair), 0)
  const together = sum(([a, b]) => (a - leftMean) * (b - rightMean))
  const leftSpread = sum(([a]) => (a - leftMean) ** 2)
  const rightSpread = sum(([, b]) => (b - rightMean) ** 2)
  const spread = Math.sqrt(leftSpread * rightSpread)
  return { value: spread === 0 ? null : together / spread, n }
}

function sent(pairs: ComparedPair[] | undefined, left: string, right: string) {
  return pairs?.find(
    ({ run_a: a, run_b: b }) => (a === left && b === right) || (a === right && b === left),
  )
}

export function pairsOf({ runs, daily, correlations }: Comparison) {
  return runs.flatMap((left, at) =>
    runs.slice(at + 1).map((right) => {
      const told = sent(correlations, left.run_id, right.run_id)
      const found = told ?? correlation(daily[left.run_id] ?? [], daily[right.run_id] ?? [])
      return { names: `${left.name} and ${right.name}`, value: found.value, n: found.n }
    }),
  )
}

export function correlationText({ value, n }: { value: number | null; n: number }) {
  if (value !== null) {
    return value.toFixed(2)
  }
  return n < MIN_SHARED_DAYS ? 'too few shared days' : 'no variation'
}
