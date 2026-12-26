import type { SmilePoint } from '../../api/types/whatif'

export interface Frame {
  low: number
  high: number
  first: number
  last: number
}

const WHOLE = 100
const PLACES = 1

export function frameOf(curves: readonly (readonly SmilePoint[])[]): Frame | null {
  const points = curves.flat().flatMap(({ strike_paise: strike, iv }) => (iv === null ? [] : [{ strike, iv }]))
  if (points.length === 0) {
    return null
  }
  const [ivs, strikes] = [points.map(({ iv }) => iv), points.map(({ strike }) => strike)]
  return { low: Math.min(...ivs), high: Math.max(...ivs), first: Math.min(...strikes), last: Math.max(...strikes) }
}

function part(value: number, from: number, to: number) {
  return Number((to === from ? WHOLE / 2 : ((value - from) / (to - from)) * WHOLE).toFixed(PLACES))
}

export function pieces(curve: readonly SmilePoint[], { low, high, first, last }: Frame): string[] {
  const runs = curve.reduce<string[][]>(
    (found, { strike_paise: strike, iv }) =>
      iv === null ? [...found, []] : [...found.slice(0, -1), [...(found.at(-1) ?? []), `${part(strike, first, last)},${part(iv, high, low)}`]],
    [[]],
  )
  return runs.filter((run) => run.length > 0).map((run) => run.join(' '))
}
