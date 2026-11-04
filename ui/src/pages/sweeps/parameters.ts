import type { DeclaredParameter, ParamValue, SetupSpec } from '../../api/types/runs'

const MOST_SHOWN = 20
const PLACES = 7
const SCALE = 10 ** PLACES

export interface PlannedParameter {
  name: string
  value: string
  count: number
  shown: string[]
  fixed: boolean
}
export interface Plan {
  parameters: PlannedParameter[]
  adjustments: string[]
  grid: number
  varies: boolean
}

function decimalText(value: ParamValue) {
  return typeof value === 'string' ? value : value.toFixed(PLACES).replace(/\.?0+$/, '')
}

function scaled(value: ParamValue) {
  return Math.round(Number(value) * SCALE)
}

export function valuesOf({ value, sweep }: DeclaredParameter) {
  if (sweep === null) {
    return { count: 1, shown: [decimalText(value)] }
  }
  if ('values' in sweep) {
    return { count: sweep.values.length, shown: sweep.values.slice(0, MOST_SHOWN).map(decimalText) }
  }
  const [from, to, step] = [scaled(sweep.from), scaled(sweep.to), scaled(sweep.step)]
  const count = Math.floor((to - from) / step) + 1
  const shown = Array.from({ length: Math.min(count, MOST_SHOWN) }, (_, index) => decimalText((from + index * step) / SCALE))
  return { count, shown }
}

function paramsUnder(node: unknown): string[] {
  if (Array.isArray(node)) {
    return node.flatMap(paramsUnder)
  }
  if (typeof node !== 'object' || node === null) {
    return []
  }
  return 'param' in node && typeof node.param === 'string' ? [node.param] : Object.values(node).flatMap(paramsUnder)
}

export function planOf(spec: SetupSpec): Plan {
  const intraday = spec.strategy_type.type === 'intraday'
  const adjusted = new Set(intraday ? [...paramsUnder(spec.filters), ...paramsUnder(spec.slippage)] : [])
  const names = Object.keys(spec.parameters)
  const parameters = names
    .filter((name) => !adjusted.has(name))
    .map((name) => {
      const parameter = spec.parameters[name]
      const { count, shown } = valuesOf(parameter)
      return { name, value: decimalText(parameter.value), count, shown, fixed: count === 1 }
    })
  return {
    parameters,
    adjustments: names.filter((name) => adjusted.has(name)),
    grid: parameters.reduce((product, each) => product * each.count, 1),
    varies: parameters.some((each) => !each.fixed),
  }
}
