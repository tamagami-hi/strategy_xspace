import type { Sweep } from '../../api/types/sweeps'

export function sweepName({ run_fields: fields, strategy }: Pick<Sweep, 'run_fields' | 'strategy'>) {
  return fields?.name || `${strategy.name}, version ${strategy.version}`
}
