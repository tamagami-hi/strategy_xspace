import type { SyntheticEvent } from 'react'
import type { TradeRow } from '../../api/types'
import type { Column } from '../../components/VirtualTable'
import { useCutTitles } from '../../components/useCutTitles'
import styles from '../../styles/trades.module.css'

export function LegsTable({ label, columns, legs }: { label: string; columns: Column<TradeRow>[]; legs: TradeRow[] }) {
  const titles = useCutTitles(legs, (leg) => leg.trade_id)
  const width = columns.reduce((sum, { rem }) => sum + rem, 0)
  const reach = (event: SyntheticEvent<HTMLTableElement>) => {
    event.stopPropagation()
    titles.reach(event)
  }
  return (
    <div className={styles.legs}>
      <table aria-label={label} style={{ width: `${width}rem` }} onPointerOver={reach} onFocus={reach}>
        <colgroup>
          {columns.map((column) => (
            <col key={column.key} style={{ width: `${column.rem}rem` }} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.key} title={titles.titleOf(null, column.key)} data-column={column.key} data-text={column.text}>
                {column.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {legs.map((leg, index) => (
            <tr key={leg.trade_id} data-index={index}>
              {columns.map((column) => (
                <td key={column.key} title={titles.titleOf(leg.trade_id, column.key)} data-column={column.key} data-text={column.text}>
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
