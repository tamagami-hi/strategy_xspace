import { Link } from '@tanstack/react-router'
import { useMarket } from '../../api/queries/admin'
import type { ArchiveSource, CandleFolder, StoreState } from '../../api/types/admin'
import { countText } from '../../format/counts'
import { known } from '../../format/unknown'
import styles from '../../styles/admin.module.css'
import shared from '../../styles/components.module.css'
import { AskLotRefresh } from './AskLotRefresh'
import { storeText } from './format'
import { LotRefreshLine } from './LotRefreshLine'
import { MarketRate } from './MarketRate'
import { ScanState } from './ScanState'
import { WideTable } from './WideTable'
import { ReadFailure } from '../../components/ReadFailure'
import { problemsOf } from './Problems'

function Archive({ sources }: { sources: ArchiveSource[] }) {
  return (
    <fieldset className={styles.panel}>
      <legend>Archive</legend>
      <WideTable>
        <thead>
          <tr>
            <th>Source</th>
            <th className={styles.figure}>Days</th>
            <th className={styles.figure}>Accepted</th>
            <th className={styles.figure}>Refused</th>
            <th className={styles.figure}>Left out</th>
            <th className={styles.figure}>Frames</th>
            <th className={styles.figure}>Refused frames</th>
            <th className={styles.figure}>Duplicates</th>
            <th>First</th>
            <th>Last</th>
          </tr>
        </thead>
        <tbody>
          {sources.map((source) => (
            <tr key={source.source}>
              <td>{source.source}</td>
              <td className={styles.figure}>{countText(source.days)}</td>
              <td className={styles.figure}>{countText(source.accepted)}</td>
              <td className={styles.figure}>{countText(source.refused)}</td>
              <td className={styles.figure}>{countText(source.left_out)}</td>
              <td className={styles.figure}>{known(source.frames, countText)}</td>
              <td className={styles.figure}>{known(source.refused_frames, countText)}</td>
              <td className={styles.figure}>{known(source.duplicates, countText)}</td>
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

function candleFolderText({ configured, available }: CandleFolder) {
  if (!configured) {
    return 'The candle folder is not configured'
  }
  return available ? 'Candles are available' : 'The candle folder cannot be read'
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
          <ScanState scan={data.scan} />
          <ReplayStore store={data.store} />
          <fieldset className={styles.panel}>
            <legend>Candles</legend>
            <p>{candleFolderText(data.candles)}</p>
          </fieldset>
          <MarketRate rate={data.risk_free_rate} brief={data.rate_import} />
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
