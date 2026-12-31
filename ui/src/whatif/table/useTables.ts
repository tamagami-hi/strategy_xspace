import type { WhatIfSetting } from '../../api/types/whatif'
import type { TableAnswer } from '../../api/types/whatifTable'
import { useKept } from '../../pages/shell/kept'
import type { Side } from '../sides'
import { useAnswer } from '../useAnswer'
import { type Asked, type Card, newCard } from './cards'

interface Tables {
  next: number
  cards: readonly Card[]
}

function first({ strikes }: Pick<WhatIfSetting, 'strikes'>): Tables {
  const atm = strikes.at_the_money_paise
  return { next: 2, cards: atm === null ? [] : [newCard(1, 'straddle', atm)] }
}

export function useTables(replay: string, setting: Pick<WhatIfSetting, 'strikes'>) {
  const [{ cards }, setTables] = useKept<Tables>(`whatif:${replay}:tables`, () => first(setting))
  return {
    cards,
    add: (side: Side, strike: number) => setTables(({ next, cards: held }) => ({ next: next + 1, cards: [...held, newCard(next, side, strike)] })),
    remove: (id: number) => setTables((held) => ({ ...held, cards: held.cards.filter((each) => each.id !== id) })),
    change: (id: number, more: Partial<Card>) =>
      setTables((held) => ({ ...held, cards: held.cards.map((each) => (each.id === id ? { ...each, ...more } : each)) })),
  }
}

export function useTable({ replay, card, asked, isSeen }: { replay: string; card: Card; asked: Asked | null; isSeen: boolean }) {
  const path = asked !== null && 'path' in asked ? asked.path : null
  return useAnswer<TableAnswer>(path === null ? null : { path, subject: `${replay} ${card.id} ${card.side}:${card.strike} ${card.down}` }, isSeen)
}
