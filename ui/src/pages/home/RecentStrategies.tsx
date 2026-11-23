import { Link } from '@tanstack/react-router'
import type { StrategyRow } from '../../api/types/strategies'
import { Card } from '../../components/Card'
import { istDateTime } from '../../format/time'
import styles from '../../styles/home.module.css'

const SHOWN = 5

export function RecentStrategies({ strategies }: { strategies: StrategyRow[] }) {
  const rows = strategies.toSorted((left, right) => right.updated_ts - left.updated_ts).slice(0, SHOWN)
  return (
    <Card title="Strategies" actions={<Link to="/strategies">All strategies</Link>}>
      {rows.length === 0 ? (
        <div className={styles.empty}>
          <p className={styles.note}>No strategy yet. Build one, then run or sweep it from here.</p>
          <Link to="/strategies/new" data-variant="primary">
            Build a strategy
          </Link>
        </div>
      ) : (
        <ul className={styles.strategies} aria-label="Changed most recently">
          {rows.map((row) => {
            const search = { strategy: row.id, version: row.latest_version }
            return (
              <li key={row.id}>
                <span className={styles.strategyName}>
                  <Link to="/strategies/$id" params={{ id: row.id }}>
                    {row.name}
                  </Link>
                  <span className={styles.note}>
                    version {row.latest_version}, changed {istDateTime(row.updated_ts)}
                  </span>
                </span>
                <span className={styles.strategyActions}>
                  <Link to="/runs/new" search={search} data-variant="secondary" aria-label={`New run of ${row.name}`}>
                    Run
                  </Link>
                  <Link to="/sweeps/new" search={search} data-variant="secondary" aria-label={`New sweep of ${row.name}`}>
                    Sweep
                  </Link>
                </span>
              </li>
            )
          })}
        </ul>
      )}
    </Card>
  )
}
