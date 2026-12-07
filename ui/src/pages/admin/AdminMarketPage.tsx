import { Link } from '@tanstack/react-router'
import { useMarket } from '../../api/queries/admin'
import type { ArchiveSource, NewestRate, StoreState } from '../../api/types/admin'
import { countText, counted } from '../../format/counts'
import { percentOfPpb } from '../../format/numbers'
import styles from '../../styles/admin.module.css'
import shared from '../../styles/components.module.css'
import { AskLotRefresh } from './AskLotRefresh'
import { storeText } from './format'
import { LotRefreshLine } from './LotRefreshLine'
import { RegistryState } from './RegistryState'
import { WideTable } from './WideTable'
import { WithdrawnDays } from './WithdrawnDays'
import { ReadFailure } from '../../components/ReadFailure'
import { problemsOf } from './Problems'

function ageText(days: number) {
  if (days === 0) {
    return 'today'
  }
  return `${counted(days, 'days')} ago`
}

function rateText(rate: NewestRate) {
  return `${percentOfPpb(rate.rate_ppb)}% from ${rate.effective_from}, entered ${ageText(rate.age_days)}`
}

function Archive({ sources }: { sources: ArchiveSource[] }) {
  return (
    <fieldset className={styles.panel}>
      <legend>Archive</legend>
      <WideTable>
        <thead>
          <tr>
            <th>Source</th>
            <th className={styles.figure}>Days</th>
            <th className={styles.figure}>Registered</th>
            <th>First</th>
            <th>Last</th>
          </tr>
        </thead>
        <tbody>
          {sources.map((source) => (
            <tr key={source.source}>
              <td>{source.source}</td>
              <td className={styles.figure}>{countText(source.days)}</td>
              <td className={styles.figure}>{countText(source.registered)}</td>
              <td>{source.first_date ?? ''}</td>
              <td>{source.last_date ?? ''}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
    </fieldset>
  )
}

function ReplayStore({ store }: { store: StoreState }) {
  return (
    <fieldset className={styles.panel}>
      <legend>Replay store</legend>
      <p>{storeText(store)}</p>
      <Link to="/admin/storage">Open the storage page</Link>
    </fieldset>
  )
}

export function AdminMarketPage() {
  const market = useMarket()
  const data = market.data
  return (
    <section className={styles.page} aria-label="Market data">
      <h2 className={shared.visuallyHidden}>Market data</h2>
      <ReadFailure what="The market data" query={market} alone={problemsOf} />
      {data && (
        <div className={styles.sections}>
          <RegistryState registry={data.registry} />
          {data.registry && (
            <WithdrawnDays
              days={data.registry.withdrawn}
              problem={data.registry.withdrawn_problem}
              sources={(data.archive?.sources ?? []).map((source) => source.source)}
            />
          )}
          <ReplayStore store={data.store} />
          <fieldset className={styles.panel}>
            <legend>Candles</legend>
            <p>{data.candles.available ? 'Candles are available' : 'no candle data yet'}</p>
          </fieldset>
          <fieldset className={styles.panel}>
            <legend>Risk-free rate</legend>
            <p>{data.risk_free_rate ? rateText(data.risk_free_rate) : 'no rate entered'}</p>
          </fieldset>
          <fieldset className={styles.panel}>
            <legend>Daily lot refresh</legend>
            <LotRefreshLine refresh={data.lot_refresh} />
            <AskLotRefresh refresh={data.lot_refresh} />
          </fieldset>
        </div>
      )}
      {data?.archive && <Archive sources={data.archive.sources} />}
    </section>
  )
}
