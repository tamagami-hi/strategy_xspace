import { useContext, useState } from 'react'
import { useUnderlyings } from '../api/queries/strategies'
import type { UnderlyingEntry } from '../api/types'
import { type Column, VirtualTable } from '../components/VirtualTable'
import styles from '../styles/builder.module.css'
import { instrumentText, reasonsOf, untrustedText } from './catalogue'
import { FieldContext, Text } from './fields'

type Pick = (name: string, kind: UnderlyingEntry['kind']) => void

function columns(value: string, onChange: Pick, group: string): Column<UnderlyingEntry>[] {
  return [
    {
      key: 'name',
      header: 'Underlying',
      rem: 10,
      cell: (entry) => (
        <label>
          <input
            type="radio"
            name={group}
            value={entry.name}
            checked={value === entry.name}
            disabled={!entry.backtestable}
            onChange={() => onChange(entry.name, entry.kind)}
          />
          {entry.name}
        </label>
      ),
    },
    { key: 'kind', header: 'Kind', rem: 8.5, cell: (entry) => `${entry.kind}, ${entry.exchange ?? 'no exchange'}` },
    {
      key: 'instruments',
      header: 'What the archive holds',
      rem: 20,
      text: 'wrap',
      cell: (entry) => (
        <ul className={styles.plain}>
          {entry.instruments.map((each) => (
            <li key={`${each.instrument} ${each.source}`}>{instrumentText(each)}</li>
          ))}
        </ul>
      ),
    },
    { key: 'untrusted', header: 'Untrusted', rem: 12, text: 'wrap', cell: (entry) => untrustedText(entry.untrusted_days) },
    {
      key: 'reasons',
      header: 'Cannot be backtested',
      rem: 20,
      text: 'wrap',
      cell: (entry) => {
        const reasons = reasonsOf(entry)
        return (
          reasons.length > 0 && (
            <ul className={styles.reasons} aria-label={`Why ${entry.name} cannot be backtested`}>
              {reasons.map((reason) => (
                <li key={reason}>{reason}</li>
              ))}
            </ul>
          )
        )
      },
    },
  ]
}

export function UnderlyingPicker({ value, onChange }: { value: string; onChange: Pick }) {
  const catalogue = useUnderlyings()
  const { sectionIds } = useContext(FieldContext)
  const [wanted, setWanted] = useState('')
  if (catalogue.isPending) {
    return <p className={styles.note}>Reading what can be backtested…</p>
  }
  if (catalogue.data === undefined) {
    return (
      <p role="alert" className={styles.problem}>
        {catalogue.error.message}
      </p>
    )
  }
  const asked = wanted.trim().toUpperCase()
  const rows = catalogue.data.underlyings.filter((entry) => entry.name.toUpperCase().includes(asked))
  return (
    <div className={styles.picker}>
      <div className={styles.row}>
        <Text label="Find an underlying" value={wanted} onChange={setWanted} />
        <p className={styles.note}>{value === '' ? 'None chosen yet' : `Chosen: ${value}`}</p>
      </div>
      <div role="radiogroup" aria-label="Underlying">
        <VirtualTable
          label="What can be backtested"
          columns={columns(value, onChange, `${sectionIds}-underlying`)}
          rows={rows}
          rowKey={(entry) => entry.name}
          empty="No underlying of that name"
        />
      </div>
    </div>
  )
}
