import type { TradeRow } from '../../api/types'
import type { Column } from '../../components/VirtualTable'
import styles from '../../styles/trades.module.css'

export function LegsTable({ label, columns, legs }: { label: string; columns: Column<TradeRow>[]; legs: TradeRow[] }) {
  return (
    <div className={styles.legs}>
      <table aria-label={label}>
        <colgroup>
          {columns.map((column) => (
            <col key={column.key} style={{ width: `${column.rem}rem` }} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.key} data-text={column.text}>
                {column.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {legs.map((leg) => (
            <tr key={leg.trade_id}>
              {columns.map((column) => (
                <td key={column.key} data-text={column.text}>
                  {column.cell(leg)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
