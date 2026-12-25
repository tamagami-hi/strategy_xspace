import { Fragment } from 'react'
import { Card } from '../../components/Card'
import { counted, partOf } from '../../format/counts'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import { LongWords } from './LongWords'
import { type FigureGroup, type Nothing, countOf, found } from './rows'

const HEADERS = ['Figure', 'This run', 'Likely range', 'Counted over', 'How it is worked out']
const TITLE = 'Every figure'
const ABOUT = 'Every number of this run, with how it is worked out.'
const EMPTY = 'Nothing to show for this run'

function Group({ group }: { group: FigureGroup }) {
  return (
    <Fragment>
      <tr>
        <th scope="colgroup" colSpan={HEADERS.length}>
          {group.title}
        </th>
      </tr>
      {group.rows.map((row) => (
        <tr key={row.key}>
          <td>{row.name}</td>
          <td data-figure data-tone={row.tone}>
            {row.value}
          </td>
          <td data-figure={row.isRange || undefined}>{row.range}</td>
          <td>{row.counted}</td>
          <td>
            <LongWords text={row.how} />
          </td>
        </tr>
      ))}
    </Fragment>
  )
}

function Empties({ rows }: { rows: Nothing[] }) {
  if (rows.length === 0) {
    return null
  }
  return (
    <Card title={EMPTY} description="What was asked of this run and could not be answered, with the reason.">
      <ul className={tabs.reasons} aria-label={EMPTY}>
        {rows.map((row) => (
          <li key={row.key}>
            <strong>{row.name}:</strong> {row.why}
          </li>
        ))}
      </ul>
    </Card>
  )
}

export function FigureList({ run, groups, empty, note }: { run: string; groups: FigureGroup[]; empty: Nothing[]; note: string }) {
  const [asked, setAsked] = useKept(`run:${run}:figures:find`, '')
  const shown = found(groups, asked)
  const all = countOf(groups)
  const kept = countOf(shown)
  return (
    <>
      <Card title={TITLE} description={`${ABOUT} ${note}`}>
        <div className={styles.controls}>
          <label>
            Find a figure
            <input type="search" value={asked} onChange={(event) => setAsked(event.target.value)} />
          </label>
        </div>
        <p className={styles.note} role="status">
          {kept === all ? counted(all, 'figures') : partOf(kept, all, 'figures')}
        </p>
        {kept > 0 && (
          <div className={styles.wide}>
            <table aria-label={TITLE} className={`${styles.metrics} ${tabs.every}`}>
              <thead>
                <tr>
                  {HEADERS.map((header) => (
                    <th key={header}>{header}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {shown.map((group) => (
                  <Group key={group.title} group={group} />
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
      <Empties rows={empty} />
    </>
  )
}
