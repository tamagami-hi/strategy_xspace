import type { Catalogue, UnderlyingEntry } from '../../src/api/types'

const spot = { instrument: 'spot' as const, source: 'INDICES/NIFTY', first_date: '2026-10-19', last_date: '2026-10-28', days: 7 }

function options(backtestable: boolean, reasons: UnderlyingEntry['reasons'] = []) {
  return {
    instrument: 'options' as const,
    source: 'INDICES/NIFTY',
    first_date: '2026-10-19',
    last_date: '2026-10-28',
    days: 7,
    trusted_days: 7,
    backtestable,
    reasons,
  }
}

const UNCLASSIFIED = {
  code: 'unclassified',
  instrument: null,
  message: 'NIFTYNXT50 is in the archive, but no exchange is classified for it',
}

export const CATALOGUE: Catalogue = {
  as_of_ts: 0,
  range: null,
  include_untrusted_days: false,
  underlyings: [
    {
      name: 'INDIAVIX',
      kind: 'index',
      exchange: 'NSE',
      instruments: [spot],
      untrusted_days: [],
      unregistered_days: [],
      backtestable: false,
      reasons: [
        { code: 'no_tradable_instrument', instrument: null, message: 'INDIAVIX has no option, future or equity in the archive' },
      ],
    },
    {
      name: 'NIFTY',
      kind: 'index',
      exchange: 'NSE',
      instruments: [spot, options(true)],
      untrusted_days: [],
      unregistered_days: [],
      backtestable: true,
      reasons: [],
    },
    {
      name: 'NIFTYNXT50',
      kind: 'index',
      exchange: null,
      instruments: [options(false, [{ ...UNCLASSIFIED, instrument: 'options' }])],
      untrusted_days: [],
      unregistered_days: ['2026-10-28'],
      backtestable: false,
      reasons: [UNCLASSIFIED],
    },
    {
      name: 'RELIANCE',
      kind: 'stock',
      exchange: 'NSE',
      instruments: [
        { instrument: 'futures', source: 'STOCKS', first_date: '2026-10-28', last_date: '2026-10-28', days: 1, backtestable: true, reasons: [] },
      ],
      untrusted_days: [],
      unregistered_days: [],
      backtestable: true,
      reasons: [],
    },
  ],
}
