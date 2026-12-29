import { useState } from 'react'
import type { LiveChain, LiveQuote } from '../../api/types/live'
import type { Side } from './chainWords'

export type Way = 'up' | 'down'

interface Held {
  now: LiveChain
  before: LiveChain | null
}

function pricesOf({ strikes }: LiveChain) {
  const price = (strike: number, side: Side, quote: LiveQuote | null) => [`${side}:${strike}`, quote?.price_paise ?? null] as const
  return new Map(strikes.flatMap(({ strike_paise: strike, ce, pe }) => [price(strike, 'ce', ce), price(strike, 'pe', pe)]))
}

function movesBetween(before: LiveChain, now: LiveChain) {
  const had = pricesOf(before)
  const moved = [...pricesOf(now)].flatMap(([contract, price]): [string, Way][] => {
    const last = had.get(contract) ?? null
    return price === null || last === null || price === last ? [] : [[contract, price > last ? 'up' : 'down']]
  })
  return new Map(moved)
}

export function useMoves(chain: LiveChain): ReadonlyMap<string, Way> {
  const [held, hold] = useState<Held>({ now: chain, before: null })
  if (held.now !== chain && held.now.ts !== chain.ts) {
    hold({ now: chain, before: held.now })
  }
  return held.before === null ? new Map() : movesBetween(held.before, held.now)
}
