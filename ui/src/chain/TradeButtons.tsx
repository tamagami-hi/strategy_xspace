import { useState } from 'react'
import styles from '../styles/chain.module.css'

export type TradeAction = 'buy' | 'sell'

export interface TradeToggles {
  held: readonly TradeAction[]
  onTrade: (action: TradeAction, lots: number) => void
  onCancel: (action: TradeAction) => void
}

const VERBS: Record<TradeAction, string> = { buy: 'Buy', sell: 'Sell' }
const LETTERS: Record<TradeAction, string> = { buy: 'B', sell: 'S' }

function wholeLots(text: string) {
  const lots = Number(text)
  return Number.isInteger(lots) && lots >= 1 ? lots : null
}

interface TradeButtonsProps extends TradeToggles {
  name: string
}

export function TradeButtons({ name, held, onTrade, onCancel }: TradeButtonsProps) {
  const [text, setText] = useState('1')
  const lots = wholeLots(text)
  const button = (action: TradeAction) => {
    const pressed = held.includes(action)
    const named = `${VERBS[action]} ${name}`
    const press = () => (pressed ? onCancel(action) : lots !== null && onTrade(action, lots))
    return (
      <button
        type="button"
        data-action={action}
        aria-pressed={pressed}
        aria-label={named}
        title={pressed ? `Cancel the ${action} of ${name}` : named}
        disabled={!pressed && lots === null}
        onClick={press}
      >
        {LETTERS[action]}
      </button>
    )
  }
  return (
    <span className={styles.trade}>
      <input type="number" min={1} step={1} inputMode="numeric" aria-label={`Lots of ${name}`} value={text} onChange={(event) => setText(event.target.value)} />
      {button('buy')}
      {button('sell')}
    </span>
  )
}
