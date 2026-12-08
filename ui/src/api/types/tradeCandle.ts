export interface TradeCandle {
  minute_start: number
  open: number
  high: number
  low: number
  close: number
  frame: 'open' | 'next_open' | 'extreme_1' | 'extreme_2' | 'close'
  point: 'open' | 'high' | 'low' | 'close'
}
