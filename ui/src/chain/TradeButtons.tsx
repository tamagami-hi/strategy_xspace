import { useState } from 'react'
import styles from '../styles/chain.module.css'

export type TradeAction = 'buy' | 'sell'

function wholeLots(text: string) {
  const lots = Number(text)
  return Number.isInteger(lots) && lots >= 1 ? lots : null
}

export function TradeButtons({ name, onTrade }: { name: string; onTrade: (action: TradeAction, lots: number) => void }) {
  const [text, setText] = useState('1')
  const lots = wholeLots(text)
  const press = (action: TradeAction) => () => lots !== null && onTrade(action, lots)
  return (
    <span className={styles.trade}>
      <input type="number" min={1} step={1} inputMode="numeric" aria-label={`Lots of ${name}`} value={text} onChange={(event) => setText(event.target.value)} />
      <button type="button" data-action="buy" aria-label={`Buy ${name}`} title={`Buy ${name}`} disabled={lots === null} onClick={press('buy')}>
        B
      </button>
      <button type="button" data-action="sell" aria-label={`Sell ${name}`} title={`Sell ${name}`} disabled={lots === null} onClick={press('sell')}>
        S
      </button>
    </span>
  )
}
