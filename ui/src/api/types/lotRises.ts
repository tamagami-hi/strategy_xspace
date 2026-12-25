export interface LotRise {
  symbol: string
  day: string
  first_day: string | null
  earliest: string | null
  was: number
  lot: number
}

export interface LotRises {
  looked: boolean
  items: LotRise[]
}
