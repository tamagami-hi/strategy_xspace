import type { Catalogue, Health, MarketStatus } from '../../api/types'
import type { CandleFolder, MarketOverview, RateImportBrief, StoreState, UsageRow } from '../../api/types/admin'
import { countText, counted, partOf } from '../../format/counts'
import { istTime } from '../../format/time'
import { bytesText } from '../admin/format'
import { openText } from '../admin/MarketRate'

export function sessionText(status: MarketStatus, now: number) {
  if (!status.trading_day) {
    return 'no session today'
  }
  if (status.session_open) {
    return status.closes_ts === null ? 'open' : `open until ${istTime(status.closes_ts)}`
  }
  if (status.opens_ts !== null && status.opens_ts > now) {
    return `opens at ${istTime(status.opens_ts)}`
  }
  return status.closes_ts === null ? 'closed' : `closed at ${istTime(status.closes_ts)}`
}

export function holdText(status: MarketStatus) {
  if (!status.trading_day) {
    return null
  }
  if (!status.hold_on) {
    return 'run through it'
  }
  if (!status.work_held) {
    return 'held while it is open'
  }
  const until = status.queued_work_starts_ts === null ? 'the close' : istTime(status.queued_work_starts_ts)
  return status.held_jobs > 0 ? `held: ${counted(status.held_jobs, 'jobs')} wait until ${until}` : `held until ${until}`
}

export function newestDay(catalogue: Catalogue) {
  const days = catalogue.underlyings.flatMap((underlying) =>
    underlying.instruments.flatMap((instrument) => (instrument.last_date === null ? [] : [instrument.last_date])),
  )
  return days.length === 0 ? 'none archived' : days.reduce((newest, day) => (day > newest ? day : newest))
}

export function backtestableText(catalogue: Catalogue) {
  const backtestable = catalogue.underlyings.filter((underlying) => underlying.backtestable).length
  return partOf(backtestable, catalogue.underlyings.length, 'underlyings')
}

export function scannedText(market: MarketOverview) {
  if (market.scan === null) {
    return 'not scanned'
  }
  const states = Object.values(market.scan.source_days)
  const scanned = states.reduce((sum, state) => sum + state.accepted + state.refused + state.left_out, 0)
  return `${counted(scanned, 'source-days')} scanned`
}

export function candlesText({ configured, available }: CandleFolder) {
  if (!configured) {
    return 'not configured'
  }
  return available ? 'available' : 'cannot be read'
}

export function storedDaysText(store: StoreState) {
  return store.configured ? counted(store.stored_days, 'days') : 'not configured'
}

export function accountsText(rows: UsageRow[]) {
  const working = rows.filter((row) => row.running_jobs > 0).length
  const accounts = counted(rows.length, 'accounts')
  return working === 0 ? accounts : `${accounts}, ${countText(working)} with work running`
}

export function storedText(rows: UsageRow[]) {
  const bytes = rows.reduce((sum, row) => sum + row.storage_bytes, 0)
  const known = rows.every((row) => row.storage_known)
  return known ? bytesText(bytes) : `at least ${bytesText(bytes)}`
}

export function budgetText(store: StoreState) {
  if (store.budget_gib === null) {
    return 'no budget set'
  }
  return store.configured ? `${bytesText(store.used_bytes)} of its ${store.budget_gib} GiB budget` : 'not configured'
}

export function rateImportText(brief: RateImportBrief) {
  if (!brief.configured) {
    return 'import not configured'
  }
  return brief.open === 0 ? "agrees with RBI's figures" : openText(brief.open)
}

export function serviceText(health: Health | undefined, failed: boolean) {
  if (failed) {
    return 'did not answer'
  }
  if (health === undefined) {
    return 'checking'
  }
  if (health.db !== 'ok') {
    return `the database is ${health.db}`
  }
  return health.status === 'ok' ? 'healthy' : 'not configured'
}

export function problemsOf(market: MarketOverview | undefined) {
  if (market === undefined) {
    return []
  }
  const scan = market.scan?.last_scan
  const refresh = market.lot_refresh.last
  const imported = market.rate_import.last
  return [
    scan?.status === 'failed' ? failedText('market scan', scan.error) : null,
    refresh?.status === 'failed' ? failedText('lot refresh', refresh.error) : null,
    imported?.status === 'failed' ? failedText('rate import', imported.error) : null,
  ].filter((problem): problem is string => problem !== null)
}

function failedText(what: string, error: string | null) {
  return error === null ? `The last ${what} failed` : `The last ${what} failed: ${error}`
}
