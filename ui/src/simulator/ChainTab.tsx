import { useState } from 'react'
import type { OrderAsked } from '../api/types/book'
import type { Chain } from '../api/types/market'
import type { ReplayState } from '../api/types/replay'
import { atmStrike } from '../chain/atm'
import { ChainTable, type TradeAsk } from '../chain/ChainTable'
import { Tabs } from '../components/Tabs'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import { useChainFeed } from '../replay/useChainFeed'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'
import layout from '../styles/simulatorDesk.module.css'
import { daysTo } from './days'
import { UnderlyingFacts } from './UnderlyingFacts'

const NO_STOCK_CHAIN = 'A stock’s day has no option chain: only its future can be traded here.'
const SYNTHETIC_BASIS = 'the ATM strike plus its call less its put, at their last prices'

function sentence(words: string) {
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}.`
}

export function syntheticFuture(chain: Chain): number | null {
  const atm = atmStrike(chain)
  const row = chain.strikes.find((each) => each.strike_paise === atm)
  const call = row?.ce?.ltp_paise ?? null
  const put = row?.pe?.ltp_paise ?? null
  return atm === null || call === null || put === null ? null : atm + call - put
}

function Synthetic({ chain }: { chain: Chain }) {
  const price = syntheticFuture(chain)
  return (
    <div role="group" aria-label="Synthetic future" className={styles.synthetic} title={SYNTHETIC_BASIS}>
      <span className={styles.label}>Synthetic future</span>
      <strong>{price === null ? 'unknown: the ATM call or put has no last price' : formatRupees(price)}</strong>
    </div>
  )
}

function ChainAt({ session, state, onTrade }: { session: ReplaySession; state: ReplayState; onTrade: (ask: TradeAsk) => void }) {
  const { chain, problem } = useChainFeed(session.id, true, state.chain_version, state.ts)
  return (
    <div className={`${styles.chain} ${layout.chainFill}`}>
      <Problems error={problem} />
      {chain === null ? (
        <p className={styles.note}>Reading the chain…</p>
      ) : (
        <>
          <div className={styles.chainHead}>
            <p className={styles.note}>The chain at {istSeconds(chain.ts)} IST</p>
            <Synthetic chain={chain} />
          </div>
          <ChainTable chain={chain} fit onTrade={onTrade} />
        </>
      )}
    </div>
  )
}

export function ChainTab({ session, state, onOrder }: { session: ReplaySession; state: ReplayState; onOrder: (order: OrderAsked) => void }) {
  const expiry = session.chain?.expiry ?? null
  const [shown, setShown] = useState(expiry ?? '')
  const onTrade = ({ strikePaise, side, action, lots }: TradeAsk) =>
    expiry !== null && onOrder({ instrument: { kind: side, expiry, strike_paise: strikePaise }, side: action, lots })
  return (
    <div className={`${styles.tab} ${layout.chainTab}`}>
      <UnderlyingFacts session={session} state={state} onOrder={onOrder} />
      {expiry === null ? (
        <p className={styles.note}>{session.noChain ? sentence(session.noChain) : NO_STOCK_CHAIN}</p>
      ) : (
        <Tabs label="Expiries" className={layout.filling} tabs={[[expiry, `${expiry} · ${daysTo(session.date, expiry)} DTE`]]} chosen={shown || expiry} onChoose={setShown}>
          <ChainAt session={session} state={state} onTrade={onTrade} />
        </Tabs>
      )}
    </div>
  )
}
