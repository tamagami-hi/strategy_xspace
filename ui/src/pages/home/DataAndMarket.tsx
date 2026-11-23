import { Link } from '@tanstack/react-router'
import { useAdminMarket } from '../../api/queries/home'
import { useMarketStatus } from '../../api/queries/session'
import { useUnderlyings } from '../../api/queries/strategies'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { type Fact, Facts } from './Facts'
import {
  backtestableText,
  holdText,
  newestDay,
  registryText,
  sessionText,
  storedDaysText,
} from './facts'

function pageLink(admin: boolean) {
  return admin ? (
    <Link to="/admin/market">Registry and archive</Link>
  ) : (
    <Link to="/replay">Replay a day</Link>
  )
}

export function DataAndMarket({ admin }: { admin: boolean }) {
  const status = useMarketStatus(true)
  const catalogue = useUnderlyings()
  const market = useAdminMarket(admin)
  const hold = status.data ? holdText(status.data) : null
  const facts: Fact[] = [
    ...(status.data ? [{ label: 'Market session', value: sessionText(status.data, Date.now()) }] : []),
    ...(hold === null ? [] : [{ label: 'Backtests in the session', value: hold }]),
    ...(catalogue.data
      ? [
          { label: 'Newest archived day', value: newestDay(catalogue.data) },
          { label: 'Backtestable', value: backtestableText(catalogue.data) },
        ]
      : []),
    ...(admin && market.data
      ? [
          { label: 'Registry', value: registryText(market.data) },
          { label: 'Replay store', value: storedDaysText(market.data.store) },
          { label: 'Candles', value: market.data.candles.available ? 'available' : 'not configured' },
        ]
      : []),
  ]
  return (
    <Card title="Data and market" actions={pageLink(admin)}>
      <ReadFailure what="The archive's catalogue" query={catalogue} />
      {admin && <ReadFailure what="The registry and the store" query={market} />}
      <Facts label="Data and market" facts={facts} />
    </Card>
  )
}
