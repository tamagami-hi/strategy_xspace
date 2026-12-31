import type { WhatIfPaise, WhatIfReason } from './whatif'

export interface PriceSeen {
  paise: number
  ts: number
}

export interface NeededLevel {
  way: 'below' | 'above'
  paise: WhatIfPaise
  missing: WhatIfReason | null
}

export interface WorthRow {
  is_settlement: boolean
  ts: number
  minutes: number | null
  times: number | null
  iv: number | null
  paise: readonly WhatIfPaise[]
  index_paise: readonly WhatIfPaise[]
  time_paise: readonly WhatIfPaise[]
  volatility_paise: readonly WhatIfPaise[]
  missing: readonly (WhatIfReason | null)[]
  needs: readonly NeededLevel[]
}

export interface TableAnswer {
  version: number
  minute_ts: number
  contract: string
  strike_paise: WhatIfPaise
  days_left: number
  lot_units: number | null
  now: {
    ts: number
    index_paise: number
    price_paise: WhatIfPaise
    price_is: 'traded' | 'typed' | 'by_the_rule'
    last_trade_paise: WhatIfPaise
    iv: number | null
  }
  wanted_paise: WhatIfPaise
  highest: PriceSeen | null
  higher_before_half_past_nine: PriceSeen | null
  levels_paise: readonly number[]
  nearest: number
  rows: readonly WorthRow[] | null
  missing: WhatIfReason | null
}
