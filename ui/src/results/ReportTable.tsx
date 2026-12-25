import type { AnalysisItem } from '../api/types/analyses'
import styles from '../styles/results.module.css'
import { itemLabel } from './analysisLabels'
import { intervalText, methodText, valueText } from './analysisValues'

const HEADERS = ['Figure', 'Value', 'Counted over', 'Likely range', 'How it is worked out']

export function ReportTable({ title, items }: { title: string; items: [string, AnalysisItem][] }) {
  const seeded = items.some(([, item]) => item.seed)
  return (
    <div className={styles.wide}>
      <table aria-label={`${title} in numbers`} className={styles.metrics}>
        <thead>
          <tr>
            {[...HEADERS, ...(seeded ? ['Seed'] : [])].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {items.map(([name, item]) => (
            <tr key={name}>
              <td title={name}>{itemLabel(name)}</td>
              <td data-figure={item.value !== null || undefined}>{valueText(name, item)}</td>
              <td data-figure>{item.n}</td>
              <td data-figure={item.ci ? true : undefined}>{intervalText(name, item)}</td>
              <td>{methodText(item, name)}</td>
              {seeded && <td data-figure>{item.seed}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
