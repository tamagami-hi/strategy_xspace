import type { Catalogue, InstrumentEntry } from '../../../src/api/types'
import { CATALOGUE } from '../../builder/catalogue'
import { json } from '../admin/serve'

export const OPTION_LEG = { instrument: { type: 'option', side: 'CE' } }
export const FUTURE_LEG = { instrument: { type: 'future', slot: 'current' } }
export const EQUITY_LEG = { instrument: { type: 'equity' } }

const SPEC = {
  underlying: { type: 'index', name: 'NIFTY' },
  strategy_type: { type: 'intraday' },
  legs: [OPTION_LEG],
  parameters: {},
  filters: { dte: null, weekdays: null, vix: null, excluded_dates: null },
  slippage: { pct_of_premium: null },
}

export const SETUP = '/runs/new?strategy=s1&version=1'
export const RANGE = '?from=2026-10-19&to=2026-10-28'

export function strategyRoutes(spec: object = {}, version: object = {}) {
  return {
    'GET /api/v1/strategies/s1': json({ id: 's1', name: 'straddle', latest_version: 1, versions: [] }),
    'GET /api/v1/strategies/s1/versions/1': json({ version: 1, spec: { ...SPEC, ...spec }, ...version }),
    'GET /api/v1/market/underlyings': json(CATALOGUE),
  }
}

export function withInstrument(name: string, instrument: Partial<InstrumentEntry> & Pick<InstrumentEntry, 'instrument'>): Catalogue {
  const copy: Catalogue = structuredClone(CATALOGUE)
  const entry = copy.underlyings.find((each) => each.name === name)
  entry?.instruments.push({
    source: 'INDICES_FnO',
    first_date: '2026-10-19',
    last_date: '2026-10-28',
    days: 7,
    backtestable: true,
    reasons: [],
    ...instrument,
  })
  return copy
}
