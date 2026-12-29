import { useLiveChain } from '../../api/queries/live'
import type { LiveChain } from '../../api/types/live'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/whatIfWhy.module.css'
import { LiveTable } from './LiveTable'
import { MoreStrikes } from './MoreStrikes'
import type { Pressing } from './PriceButton'
import { PRESS, aroundTheMoney } from './chainWords'
import { FROM_THE_FILE, NO_LIVE_PRICES, OLD_PRICES, followedText, hasOldPrices, standText, stoppedText } from './liveWords'
import { useShownStrikes } from './useShownStrikes'

function Said({ words, className }: { words: string | null; className?: string }) {
  return words === null ? null : <p className={className}>{words}</p>
}

function Prices({ chain, ...pressing }: { chain: LiveChain } & Pressing) {
  const near = aroundTheMoney(chain)
  const rows = useShownStrikes(near, chain.strikes)
  if (chain.strikes.length === 0) {
    return <p className={styles.held}>{NO_LIVE_PRICES}</p>
  }
  return (
    <>
      <Said words={stoppedText(chain)} className={styles.held} />
      <Said words={standText(chain)} />
      <LiveTable chain={chain} rows={rows} {...pressing} />
      <MoreStrikes near={near.length} whole={chain.strikes.length} />
      <Said words={hasOldPrices(chain) ? OLD_PRICES : null} className={styles.small} />
      <Said words={chain.from === 'file' ? FROM_THE_FILE : null} className={styles.small} />
      <Said words={followedText(chain)} className={styles.small} />
      <Said words={PRESS} className={styles.small} />
    </>
  )
}

export function LiveChainNow({ underlying, isSeen, ...pressing }: { underlying: string; isSeen: boolean } & Pressing) {
  const query = useLiveChain(underlying, isSeen)
  return (
    <>
      <ReadFailure what="The live chain" query={query} />
      {query.data && <Prices chain={query.data} {...pressing} />}
    </>
  )
}
