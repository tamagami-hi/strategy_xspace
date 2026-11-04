import type { Enforced, StoreState } from '../../api/types/admin'

const UNITS = ['KiB', 'MiB', 'GiB', 'TiB']
const STEP = 1024
export const BYTES_PER_GIB = STEP ** 3

export function bytesText(bytes: number) {
  if (bytes < STEP) {
    return `${bytes} B`
  }
  const power = Math.min(Math.floor(Math.log(bytes) / Math.log(STEP)), UNITS.length)
  return `${(bytes / STEP ** power).toFixed(2)} ${UNITS[power - 1]}`
}

export function countText(count: number) {
  return count.toLocaleString('en-IN')
}

export function daysText(count: number) {
  return count === 1 ? '1 day' : `${countText(count)} days`
}

export function storeText(store: StoreState) {
  if (store.configured) {
    return `${daysText(store.stored_days)} stored, ${bytesText(store.used_bytes)} of ${store.budget_gib} GiB`
  }
  const reason = store.budget_gib === null ? 'No budget is set' : "The store's folder is not configured"
  return `${reason}: every day replays from the archive`
}

export function enforcedText(done: Enforced) {
  const parts = [`${bytesText(done.used_bytes)} used`]
  if (done.evicted.length > 0) {
    parts.push(`evicted ${done.evicted.join(', ')}`)
  }
  if (done.pinned.length > 0) {
    parts.push(`kept while in use ${done.pinned.join(', ')}`)
  }
  return parts.join(', ')
}
