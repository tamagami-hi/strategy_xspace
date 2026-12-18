import styles from '../styles/builder.module.css'
import type { Draft } from './draft'
import { Choose, Numeric } from './fields'

const PICKS = [['highest_premium', 'the richest premium']] as const

export const ALONE_WHY = 'One position at a time chooses every open itself, so a leg has no re-entry or lazy leg of its own.'

interface OneProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
}

export function OneAtATimeFields({ draft, update }: OneProps) {
  return (
    <div className={styles.row}>
      <label>
        <input type="checkbox" checked={draft.oneAtATime} onChange={(event) => update({ oneAtATime: event.target.checked })} />
        One position at a time
      </label>
      {draft.oneAtATime && (
        <>
          <Choose label="When flat, open" value={draft.onePick} options={PICKS} onChange={(onePick) => update({ onePick })} path="/one_at_a_time/pick" />
          <Numeric
            label="Max entries"
            value={draft.oneMaxEntries}
            onChange={(oneMaxEntries) => update({ oneMaxEntries })}
            path="/one_at_a_time/max_entries"
          />
          <p className={styles.note}>
            While any leg holds a position, no leg opens. When flat, every leg is chosen by its own rule and floor, and the one priced highest opens.
          </p>
        </>
      )}
    </div>
  )
}
