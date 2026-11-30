import type { Chain } from '../api/types/market'

interface Held {
  strikePaise: number
  calls: bigint
  puts: bigint
}

export interface Payout {
  strikePaise: number
  payout: bigint
}

export interface MaxPain {
  strikePaise: number | null
  read: number
  leftOut: number
}

function held(chain: Chain): Held[] {
  return chain.strikes.flatMap((row) => {
    const calls = row.ce?.oi ?? null
    const puts = row.pe?.oi ?? null
    return calls === null || puts === null ? [] : [{ strikePaise: row.strike_paise, calls: BigInt(calls), puts: BigInt(puts) }]
  })
}

function inTheMoney(by: number) {
  return by > 0 ? BigInt(by) : 0n
}

function paidAt(expiry: number, read: Held[]) {
  return read.reduce(
    (sum, each) =>
      sum + each.calls * inTheMoney(expiry - each.strikePaise) + each.puts * inTheMoney(each.strikePaise - expiry),
    0n,
  )
}

export function payouts(chain: Chain): Payout[] {
  const read = held(chain)
  return read.map(({ strikePaise }) => ({ strikePaise, payout: paidAt(strikePaise, read) }))
}

function least(best: Payout, each: Payout) {
  const lower = each.payout < best.payout || (each.payout === best.payout && each.strikePaise < best.strikePaise)
  return lower ? each : best
}

export function maxPain(chain: Chain): MaxPain {
  const read = held(chain)
  const leftOut = chain.strikes.length - read.length
  const open = read.some((each) => each.calls > 0n || each.puts > 0n)
  if (!open) {
    return { strikePaise: null, read: read.length, leftOut }
  }
  return { strikePaise: payouts(chain).reduce(least).strikePaise, read: read.length, leftOut }
}
