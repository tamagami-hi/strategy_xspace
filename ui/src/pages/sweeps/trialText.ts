import type { ParamValue } from '../../api/types/runs'

export function parametersText(parameters: Record<string, ParamValue>) {
  return Object.entries(parameters)
    .map(([name, value]) => `${name} ${value}`)
    .join(', ')
}
