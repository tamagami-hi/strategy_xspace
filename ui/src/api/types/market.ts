export interface ChainSide {
  security_id: number
  ltp_paise: number | null
  bid_paise: number | null
  ask_paise: number | null
  oi: number | null
  volume: number | null
  iv: number | null
  delta: number | null
}
export interface ChainStrike {
  strike_paise: number
  ce: ChainSide | null
  pe: ChainSide | null
}
export interface Chain {
  ts: number
  spot_paise: number | null
  vix_x100: number | null
  expiry: string | null
  forward_paise: number | null
  risk_free_rate_ppb: number | null
  strikes: ChainStrike[]
}
export interface MarketDay {
  date: string
  in_store: boolean
  seconds: number | null
  expiry: string | null
  schema_version: number
  axis_trusted: boolean
}
export interface MarketDays {
  days: MarketDay[]
}
