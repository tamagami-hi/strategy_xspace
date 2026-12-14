import { useItems } from '../../api/queries/admin'
import type { ChargeRow } from '../../api/types/admin'
import { counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { CHARGES } from './costSpecs'

const OTHER: Record<string, string> = { buy: 'sell', sell: 'buy' }

function groupOf(row: ChargeRow) {
  return `${row.exchange} ${row.instrument_kind} ${row.component}`
}

export function oneSided(rows: readonly ChargeRow[]) {
  const groups = new Map<string, ChargeRow[]>()
  for (const row of rows) {
    groups.set(groupOf(row), [...(groups.get(groupOf(row)) ?? []), row])
  }
  return [...groups].flatMap(([group, members]) => {
    const sides = new Set(members.map((row) => row.side))
    const [side] = sides
    if (sides.size !== 1 || !(side in OTHER)) {
      return []
    }
    const newest = members.reduce((a, b) => (b.effective_from > a.effective_from ? b : a))
    const earlier = members.length > 1 ? `, and ${counted(members.length - 1, 'earlier rows')}` : ''
    return [`${group} is entered for the ${side} side only (${CHARGES.name(newest)}${earlier}): a ${OTHER[side]} pays none of it.`]
  })
}

export function OneSided() {
  const charges = useItems<ChargeRow>(CHARGES.queryKey, CHARGES.path)
  const lines = oneSided(charges.data?.items ?? [])
  if (lines.length === 0) {
    return null
  }
  return (
    <div role="note" aria-label="Charges entered for one side only" className={styles.note}>
      {lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  )
}
