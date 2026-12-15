import { type TradeFilters, typedDte } from '../api/queries/results'
import { DTES, WEEKDAYS } from '../builder/draft'
import { Chips, Choose, Text } from '../builder/fields'
import styles from '../styles/results.module.css'
import { reasonName } from '../format/reasons'
import { EXIT_REASONS, monthsOf } from './tradeFilters'

function DateField({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <label>
      {label}
      <input type="date" value={value} onChange={(event) => onChange(event.target.value)} />
    </label>
  )
}

export function TradeFilterBar({
  dteLabel = 'DTE',
  filters,
  from,
  to,
  onChange,
}: {
  dteLabel?: string
  filters: TradeFilters
  from: string
  to: string
  onChange: (patch: Partial<TradeFilters>) => void
}) {
  const months = monthsOf(from, to).map((month) => [month, month] as const)
  const reasons = EXIT_REASONS.map((reason) => [reason, reasonName(reason)] as const)
  return (
    <div className={styles.controls}>
      <Chips label={dteLabel} all={DTES} chosen={filters.dte} onChange={(dte) => onChange({ dte })} />
      <Text label="Other DTE" value={filters.moreDte} onChange={(moreDte) => onChange({ moreDte })} />
      <Chips label="Weekday" all={WEEKDAYS} chosen={filters.weekdays as typeof WEEKDAYS} onChange={(weekdays) => onChange({ weekdays })} />
      <Choose label="Month" value={filters.month} options={[['', 'any'], ...months]} onChange={(month) => onChange({ month })} />
      <Text label="Leg" value={filters.leg} onChange={(leg) => onChange({ leg })} />
      <Choose
        label="Exit reason"
        value={filters.exitReason}
        options={[['', 'any'], ...reasons]}
        onChange={(exitReason) => onChange({ exitReason })}
      />
      <Choose
        label="Win or loss"
        value={filters.result}
        options={[
          ['', 'either'],
          ['win', 'win'],
          ['loss', 'loss'],
        ]}
        onChange={(result) => onChange({ result })}
      />
      <DateField label="From" value={filters.from} onChange={(value) => onChange({ from: value })} />
      <DateField label="To" value={filters.to} onChange={(value) => onChange({ to: value })} />
      {typedDte(filters.moreDte) === null && (
        <p role="alert" className={styles.problem}>
          Type other DTE values as whole days, e.g. 7, 12
        </p>
      )}
    </div>
  )
}
