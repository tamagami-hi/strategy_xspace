export type BookKind = 'CE' | 'PE' | 'FUT'
export type BookSide = 'buy' | 'sell'
export interface BookInstrument {
  kind: BookKind
  expiry: string
  strike_paise: number | null
}
export interface BookExit {
  ts: number
  lots: number
  quantity: number
  price_paise: number
  realised_paise: number | null
}
export interface BookLeg {
  id: number
  instrument: BookInstrument
  security_id: number | null
  side: BookSide
  lots: number
  entered_lots: number
  lot_size: number
  lot_size_verified: boolean
  quantity: number
  entry_paise: number
  entry_ts: number
  ltp_paise: number | null
  mtm_paise: number | null
  exits: BookExit[]
  realised_paise: number | null
}
export interface ManualBook {
  ts: number
  legs: BookLeg[]
  realised_paise: number | null
  unrealised_paise: number | null
  total_paise: number | null
}
export interface OrderAsked {
  instrument: { kind: BookKind; expiry: string; strike_paise?: number }
  side: BookSide
  lots: number
}
export interface OrderFilled {
  ts: number
  price_ts: number
  instrument: BookInstrument
  security_id: number | null
  side: BookSide
  lots: number
  quantity: number
  price_paise: number
  closed: { leg: number; lots: number; realised_paise: number | null }[]
  opened_leg: number | null
  book: ManualBook
}
