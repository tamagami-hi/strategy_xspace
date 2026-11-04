import { useState } from 'react'
import { ChainTable } from '../chain/ChainTable'
import { istSeconds } from '../format/time'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/replay.module.css'
import { useChainFeed } from './useChainFeed'

export function ChainPanel({ replay, version, ts }: { replay: string; version: number | null; ts: number }) {
  const [open, setOpen] = useState(false)
  const { chain, problem } = useChainFeed(replay, open, version, ts)
  return (
    <section className={styles.panel} aria-label="The option chain at this second">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
        {open ? 'Hide the option chain' : 'Show the option chain'}
      </button>
      {open && <Problems error={problem} />}
      {open && version === null && <p className={styles.note}>Waiting for the first state of the session</p>}
      {open && chain && (
        <>
          <p className={styles.note}>The chain at {istSeconds(chain.ts)} IST</p>
          <ChainTable chain={chain} />
        </>
      )}
    </section>
  )
}
