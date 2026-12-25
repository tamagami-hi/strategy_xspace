import { useMemo } from 'react'
import { useTable } from '../../api/queries/analyses'
import { useBreakdown } from '../../api/queries/results'
import type { BreakdownBy, BreakdownRow, DteBasis } from '../../api/types'
import type { TradeUnit } from '../../api/types/positions'
import { BreakdownBars } from '../../charts/BreakdownBars'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { cellParts, partsText } from '../../format/causes'
import { UNKNOWN, known } from '../../format/unknown'
import { problemsOf } from '../../pages/admin/Problems'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import { FigureBody } from '../AnalysisView'
import { type Suite, inSuite } from '../Suite'
import { shownOr } from '../Unknown'
import { ChartCard } from '../ChartCard'
import { percentOf, wholeRupees } from '../summary/words'
import { bucketName } from './bucketNames'
import { QUESTIONS, type Question, type Told, toldOf } from './questions'
import { type ToldRow, halvesText, rangeText, toldRows } from './told'

const ENGINE = ['Won', 'Average trade', 'Net profit', 'Average win', 'Average loss', 'Best', 'Worst']
const TOLD = ['Average', 'Likely range of the average', 'Net profit', 'Same sign in both halves of the run']
const BY_DAY = 'terciles'

function averageOf(row: BreakdownRow) {
  return row.net_pnl_paise === null || row.trades === 0 ? null : row.net_pnl_paise / row.trades
}

function Unbarred({ rows }: { rows: BreakdownRow[] }) {
  const unknown = rows.filter((row) => row.net_pnl_paise === null)
  if (unknown.length === 0) {
    return null
  }
  const parts = cellParts([...new Set(unknown.flatMap((row) => row.unknown ?? []))], 'net')
  const keys = unknown.map((row) => row.key).join(', ')
  const why = parts.length === 0 ? '' : `: ${partsText(parts)} unknown on its trades`
  return <p className={styles.note}>{`No bar for ${keys}, whose net profit is unknown${why}`}</p>
}

function EngineTable({ name, unit, rows }: { name: string; unit: string; rows: BreakdownRow[] }) {
  const money = (row: BreakdownRow, paise: number | null) => shownOr(paise, wholeRupees, row.unknown, 'net')
  return (
    <div className={styles.wide}>
      <table aria-label={name} className={styles.table}>
        <thead>
          <tr>
            {[name, unit, ...ENGINE].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key}>
              <td>{row.key}</td>
              <td>{row.trades}</td>
              <td>{shownOr(row.win_rate, (rate) => percentOf(rate), row.unknown, 'net')}</td>
              <td>{money(row, averageOf(row))}</td>
              <td>{money(row, row.net_pnl_paise)}</td>
              <td>{money(row, row.avg_win_paise)}</td>
              <td>{money(row, row.avg_loss_paise)}</td>
              <td>{money(row, row.max_profit_paise)}</td>
              <td>{money(row, row.max_loss_paise)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function ToldTable({ name, unit, rows }: { name: string; unit: string; rows: ToldRow[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label={name} className={styles.table}>
        <thead>
          <tr>
            {[name, unit, ...TOLD].map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.bucket}>
              <td>{row.bucket}</td>
              <td>{known(row.trades, String)}</td>
              <td>{known(row.average, wholeRupees)}</td>
              <td>{rangeText(row)}</td>
              <td>{known(row.net, wholeRupees)}</td>
              <td>{halvesText(row.holds)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function AverageChart({ suite, told, unit }: { suite: Suite; told: Told; unit: string }) {
  const name = inSuite(told.figure, suite.figures) ?? told.figure
  return (
    <ChartCard title={`The average ${unit}`} line="Each bar is an average, and the thin line on it is the range it could really be in.">
      <FigureBody id={suite.id} name={name} />
    </ChartCard>
  )
}

function named(question: Question, rows: BreakdownRow[], basis: DteBasis | undefined) {
  return rows.map((row) => {
    const key = question.by === 'leg' ? String(Number(row.key) + 1) : row.key
    return { ...row, key: bucketName(question.key, key, basis) }
  })
}

function Broken({
  run,
  view,
  question,
  by,
  count,
  suite,
}: {
  run: string
  view: string
  question: Question
  by: BreakdownBy
  count: TradeUnit
  suite: Suite
}) {
  const breakdown = useBreakdown(run, view, by, count)
  const found = breakdown.data
  const answered = found === undefined || found.by === by ? question : (QUESTIONS.find((each) => each.by === found.by) ?? question)
  const unit = found?.trades_counted ?? 'legs'
  const rows = useMemo(() => named(answered, found?.rows ?? [], found?.dte_basis), [answered, found])
  const told = unit === 'legs' ? answered.toldByLeg : answered.told
  const drawn = told !== undefined && inSuite(told.figure, suite.figures) !== null
  if (found !== undefined && found.rows.every((row) => row.key === UNKNOWN)) {
    return <p className={styles.note}>{found.rows.length === 0 ? 'This view has no trade.' : 'Not known for any trade of this run.'}</p>
  }
  return (
    <>
      <ReadFailure what="The answer" query={breakdown} alone={problemsOf} />
      {found && (
        <div className={tabs.stacked}>
          <EngineTable name={answered.name} unit={unit === 'legs' ? 'Legs' : 'Trades'} rows={rows} />
          {drawn ? (
            <AverageChart suite={suite} told={told} unit={unit === 'legs' ? 'leg' : 'trade'} />
          ) : (
            <ChartCard title="Net profit" line={null}>
              <BreakdownBars name={answered.name} rows={rows} />
              <Unbarred rows={rows} />
            </ChartCard>
          )}
        </div>
      )}
    </>
  )
}

function Answered({ question, told, suite }: { question: Question; told: Told; suite: Suite }) {
  const table = useTable(suite.id, told.table, suite.tables.includes(told.table))
  const rows = toldRows(table.data?.rows ?? [], told.breakdown).map((row) => ({
    ...row,
    bucket: bucketName(question.key, row.bucket),
  }))
  const unit = question.key === BY_DAY ? 'day' : question.told ? 'trade' : 'leg'
  return (
    <div className={tabs.stacked}>
      <ReadFailure what="The answer" query={table} />
      {rows.length > 0 && (
        <ToldTable name={question.name} unit={`${unit.charAt(0).toUpperCase()}${unit.slice(1)}s`} rows={rows} />
      )}
      <AverageChart suite={suite} told={told} unit={unit} />
    </div>
  )
}

function CountedBy({ count, onCount }: { count: TradeUnit; onCount: (count: TradeUnit) => void }) {
  const choices = [
    ['positions', 'Whole trades'],
    ['legs', 'Each leg'],
  ] as const
  return (
    <div role="group" aria-label="Count" className={tabs.switch}>
      {choices.map(([value, label]) => (
        <button key={value} type="button" aria-pressed={count === value} onClick={() => onCount(value)}>
          {label}
        </button>
      ))}
    </div>
  )
}

export function QuestionCard({ run, view, question, suite }: { run: string; view: string; question: Question; suite: Suite }) {
  const [chosen, setChosen] = useKept<TradeUnit>(`run:${run}:works:count`, 'positions')
  const told = toldOf(question)
  const count = question.legsOnly ? 'legs' : chosen
  const counts = question.by !== undefined && !question.legsOnly
  return (
    <Card
      title={question.name}
      description={question.about}
      actions={counts && <CountedBy count={count} onCount={setChosen} />}
    >
      {question.by !== undefined ? (
        <Broken run={run} view={view} question={question} by={question.by} count={count} suite={suite} />
      ) : (
        told && <Answered question={question} told={told} suite={suite} />
      )}
    </Card>
  )
}
