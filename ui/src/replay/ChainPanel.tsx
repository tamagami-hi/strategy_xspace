import { useState } from 'react'
import { ChainTable } from '../chain/ChainTable'
import { Drawer } from '../components/Drawer'
import { istSeconds } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { useChainFeed } from './useChainFeed'

export const CHAIN_TITLE = 'The option chain at this second'

export function ChainPanel({ replay, version, ts }: { replay: string; version: number | null; ts: number }) {
  const [open, setOpen] = useState(false)
  const { chain, problem } = useChainFeed(replay, open, version, ts)
  return (
    <>
      <button type="button" aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(true)}>
        Show the option chain
      </button>
      <Drawer label={CHAIN_TITLE} wide open={open} onClose={() => setOpen(false)}>
        <section className={styles.chain} aria-label={CHAIN_TITLE}>
          <Problems error={problem} />
          {version === null && <p className={styles.note}>Waiting for the first state of the session</p>}
          {chain && (
            <>
              <p className={styles.note}>The chain at {istSeconds(chain.ts)} IST</p>
              <ChainTable chain={chain} tall />
            </>
          )}
        </section>
      </Drawer>
    </>
  )
}
