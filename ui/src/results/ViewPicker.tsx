import { useAdjustments } from '../api/queries/results'
import type { AdjustmentRow } from '../api/types'
import { Menu } from '../components/Menu'
import { ChevronDownIcon } from '../components/icons'
import { tradesText } from '../format/positions'
import styles from '../styles/results.module.css'
import { settingsText, withChoice } from './panelState'
import { valueText } from './Tiles'
import { netBasis } from './tileViews'

export const BASE_VIEW = 'Base view'

function detailOf(row: AdjustmentRow) {
  const { net_pnl: net, trades, win_rate: rate, max_drawdown: drawdown } = row.metrics
  const analysis = row.analysis_status ? `, analysis ${row.analysis_status}` : ''
  const traded = tradesText({ ...row.metrics, trades })
  const basis = netBasis(row.metrics)
  return `net ${valueText(net)}${basis ? ` ${basis}` : ''}, ${traded}; win rate ${valueText(rate)}, drawdown ${valueText(drawdown)}${analysis}`
}

export function ViewPicker({ run, view, onView }: { run: string; view: string; onView: (view: string) => void }) {
  const adjustments = useAdjustments(run, true)
  const rows = adjustments.data?.items ?? []
  const shown = rows.find((row) => row.adjustment_id === view)
  return (
    <Menu
      label="Choose the view"
      variant="secondary"
      align="start"
      wide
      button={
        <>
          <span className={styles.pickerText}>
            View: {view === 'base' || !shown ? BASE_VIEW : settingsText(withChoice(shown), shown.metrics.labels)}
          </span>
          <ChevronDownIcon />
        </>
      }
      items={[
        {
          label: BASE_VIEW,
          detail: "The strategy's own filters and slippage percentage",
          checked: view === 'base',
          onSelect: () => onView('base'),
        },
        ...rows.map((row) => ({
          label: settingsText(withChoice(row), row.metrics.labels),
          detail: detailOf(row),
          checked: view === row.adjustment_id,
          onSelect: () => onView(row.adjustment_id),
        })),
      ]}
    />
  )
}
