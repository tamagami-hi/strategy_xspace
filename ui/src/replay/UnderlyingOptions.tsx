import { hasOptionChain, minutesOnly, underlyingLabel } from '../api/catalogue'
import type { UnderlyingEntry } from '../api/types'

export function canReplay(entry: UnderlyingEntry) {
  return (
    hasOptionChain(entry) ||
    minutesOnly(entry) ||
    (entry.kind === 'stock' && entry.instruments.some((each) => each.instrument === 'equity'))
  )
}

function Group({ label, entries }: { label: string; entries: readonly UnderlyingEntry[] }) {
  if (entries.length === 0) {
    return null
  }
  return (
    <optgroup label={label}>
      {entries.map((each) => (
        <option key={each.name} value={each.name}>
          {underlyingLabel(each)}
        </option>
      ))}
    </optgroup>
  )
}

export function UnderlyingOptions({ offered }: { offered: readonly UnderlyingEntry[] | undefined }) {
  const entries = offered ?? []
  return (
    <>
      <option value="">choose one</option>
      <Group label="Indices, with their option chains" entries={entries.filter((each) => each.kind === 'index')} />
      <Group label="F&O stocks" entries={entries.filter((each) => each.kind === 'stock')} />
    </>
  )
}
