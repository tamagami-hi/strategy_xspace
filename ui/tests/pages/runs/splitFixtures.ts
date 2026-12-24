import type { Catalogue, StockSplit } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'

export const BONUS: StockSplit = {
  id: 1,
  symbol: 'RELIANCE',
  first_day: '2026-10-28',
  new_shares: 2,
  old_shares: 1,
  kind: 'bonus',
  confirmed: true,
}

export function withSplits(splits: StockSplit[]): Catalogue {
  const underlyings = CATALOGUE.underlyings.map((entry) => (entry.name === 'RELIANCE' ? { ...entry, splits } : entry))
  return { ...CATALOGUE, underlyings }
}
