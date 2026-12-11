import { useMemo, useState } from 'react'
import type { ManualBook } from '../api/types/book'
import type { ReplayState } from '../api/types/replay'
import { type LinePoint, PriceChart } from '../charts/PriceChart'
import { formatRupees } from '../format/rupees'
import { ChartGrid } from '../replay/charts/ChartGrid'
import { remembered } from '../replay/charts/layouts'
import { EMPTY_BOOK } from '../replay/levelBook'
import { useInstrumentsOf } from '../replay/useInstrumentsOf'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'
import { activityOf, marksOf } from './activity'

type Shown = 'underlying' | 'mtm' | 'both'
const CHOICES: readonly (readonly [Shown, string])[] = [
  ['underlying', 'The underlying'],
  ['mtm', 'The book’s MTM'],
  ['both', 'Both'],
]
const NO_FILLS: never[] = []

function Underlying({ session, state }: { session: ReplaySession; state: ReplayState }) {
  const ids = (state.positions ?? []).map((position) => position.security_id)
  const key = ids.join(' ')
  const stable = useMemo(() => ids, [key])
  const instruments = useInstrumentsOf(stable)
  const [looks, setLooks] = useState(() => remembered().looks)
  return (
    <div className={styles.underlyingChart}>
      <ChartGrid
        session={session}
        state={state}
        fills={NO_FILLS}
        levels={EMPTY_BOOK}
        instruments={instruments}
        layout="one"
        looks={looks}
        shown={null}
        onLooks={setLooks}
      />
    </div>
  )
}

function BookLine({ book, line, underlying }: { book: ManualBook | null; line: LinePoint[]; underlying: string }) {
  const marks = useMemo(() => marksOf(activityOf(book, underlying)), [book, underlying])
  return (
    <div className={styles.mtmChart}>
      <PriceChart label="The book’s MTM" points={line} marks={marks} price={formatRupees} />
      <p className={styles.note}>The book’s total MTM at each second watched since the day opened here.</p>
    </div>
  )
}

export function ChartsTab({ session, state, line }: { session: ReplaySession; state: ReplayState; line: LinePoint[] }) {
  const [shown, setShown] = useState<Shown>('underlying')
  const book = state.book ?? null
  return (
    <div className={styles.tab}>
      <label className={styles.picker}>
        <span>Show</span>
        <select value={shown} onChange={(event) => setShown(CHOICES.find(([value]) => value === event.target.value)?.[0] ?? 'underlying')}>
          {CHOICES.map(([value, name]) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      </label>
      {shown !== 'mtm' && <Underlying session={session} state={state} />}
      {shown !== 'underlying' && <BookLine book={book} line={line} underlying={session.underlying} />}
    </div>
  )
}
