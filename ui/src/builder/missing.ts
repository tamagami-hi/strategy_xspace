import type { Draft } from './draft'
import { isUnset, listed, said, sentence } from './plainParts'

export function missingBasics({ underlying, name }: Pick<Draft, 'underlying' | 'name'>): string | null {
  const missing = said([
    underlying === '' ? 'choose an underlying' : null,
    isUnset(name) ? 'give the strategy a name' : null,
  ])
  return missing.length === 0 ? null : sentence(`${listed(missing)} to check and save it`)
}
