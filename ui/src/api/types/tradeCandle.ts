export type CandleFrame = 'open' | 'next_open' | 'extreme_1' | 'extreme_2' | 'close'

export interface TradeCandle {
  minute_start: number
  open: number
  high: number
  low: number
  close: number
  frame: CandleFrame
  point: 'open' | 'high' | 'low' | 'close'
  between?: { from: CandleFrame; fraction: number }
  beyond_fill_paise?: number
}
