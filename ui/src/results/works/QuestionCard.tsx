import { type ReactNode, useMemo } from 'react'
import { useTable } from '../../api/queries/analyses'
import { useBreakdown } from '../../api/queries/results'
import type { BreakdownBy, BreakdownRow, DteBasis } from '../../api/types'
import type { TradeUnit } from '../../api/types/positions'
import { BreakdownBars } from '../../charts/BreakdownBars'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import { cellParts, partsText } from '../../format/causes'
import { countText } from '../../format/counts'
import { UNKNOWN, known } from '../../format/unknown'
import { problemsOf } from '../../pages/admin/Problems'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import { FigureBody } from '../AnalysisView'
import { type Suite, inSuite } from '../Suite'
import { shownOr } from '../Unknown'
import { ChartCard } from '../ChartCard'
import { figureLine } from '../analysisLabels'
import { percentOf, sentence, wholeRupees } from '../summary/words'
import { bucketName } from './bucketNames'
import { type AnalysisQuestion, type EngineQuestion, QUESTIONS, type Question, isEngines } from './questions'
import { type ToldRow, type ToldTable, averagedOver, halvesText, lackingText, rangeText, toldTable } from './told'

const ENGINE = ['Net profit', 'Average win', 'Average loss', 'Best', 'Worst']
const COUNTED_LEGS = 'legs'
const NONE = 'none'
const RANGED_LINE = 'Each bar is an average, and the thin line on it is the range it could really be in.'

function averageOf(row: BreakdownRow) {
  return row.net_pnl_paise === null || row.trades === 0 ? null : row.net_pnl_paise / row.trades
}

function Unbarred({ rows, unit }: { rows: BreakdownRow[]; unit: string }) {
  const unknown = rows.filter((row) => row.net_pnl_paise === null)
  if (unknown.length === 0) {
    return null
  }
  const parts = cellParts([...new Set(unknown.flatMap((row) => row.unknown ?? []))], 'net')
  const keys = unknown.map((row) => row.key).join(', ')
  const why = parts.length === 0 ? '' : `: ${partsText(parts)} unknown on its ${unit}s`
  return <p className={styles.note}>{`No bar for ${keys}, whose net profit is unknown${why}`}</p>
}

function EngineTable({ name, unit, rows }: { name: string; unit: string; rows: BreakdownRow[] }) {
  const headers = [name, `${sentence(unit)}s`, 'Won', `Average ${unit}`, ...ENGINE]
  const money = (row: BreakdownRow, paise: number | null) => shownOr(paise, wholeRupees, row.unknown, 'net')
  const side = (row: BreakdownRow, paise: number | null) => (paise === null && row.win_rate !== null ? NONE : money(row, paise))
  return (
    <div className={styles.wide}>
      <table aria-label={name} className={styles.table}>
        <thead>
          <tr>
            {headers.map((header) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key}>
              <td>{row.key}</td>
              <td>{countText(row.trades)}</td>
              <td>{shownOr(row.win_rate, (rate) => percentOf(rate), row.unknown, 'net')}</td>
              <td>{money(row, averageOf(row))}</td>
              <td>{money(row, row.net_pnl_paise)}</td>
              <td>{side(row, row.avg_win_paise)}</td>
              <td>{side(row, row.avg_loss_paise)}</td>
              <td>{money(row, row.max_profit_paise)}</td>
              <td>{money(row, row.max_loss_paise)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function withCause(shown: string, cause: string | null) {
  return (
    <>
      {shown}
      {cause && <span className={styles.cause}>{cause}</span>}
    </>
  )
}

function toldColumns(unit: string, { ranged, halved }: ToldTable): (readonly [string, (row: ToldRow) => ReactNode])[] {
  return [
    [`${sentence(unit)}s`, (row) => known(row.trades, countText)],
    ['Average', (row) => withCause(known(row.average, wholeRupees), averagedOver(row))],
    ...(ranged ? [['Likely range of the average', rangeText] as const] : []),
    ['Net profit', (row) => withCause(known(row.net, wholeRupees), lackingText(row, unit))],
    ...(halved ? [['Same sign in both halves of the run', halvesText] as const] : []),
  ]
}

function ToldAnswer({ name, unit, table }: { name: string; unit: string; table: ToldTable }) {
  const columns = toldColumns(unit, table)
  return (
    <div className={styles.wide}>
      <table aria-label={name} className={styles.table}>
        <thead>
          <tr>
            <th>{name}</th>
            {columns.map(([header]) => (
              <th key={header}>{header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.rows.map((row) => (
            <tr key={row.bucket}>
              <td>{row.bucket}</td>
              {columns.map(([header, cell]) => (
                <td key={header}>{cell(row)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function AverageChart({ suite, name, unit, line }: { suite: Suite; name: string; unit: string; line: string | null }) {
  return (
    <ChartCard title={`The average ${unit}`} line={line}>
      <FigureBody id={suite.id} name={name} />
    </ChartCard>
  )
}

function questionOf(by: BreakdownBy | undefined) {
  return QUESTIONS.filter(isEngines).find((each) => each.by === by)
}

function named(question: EngineQuestion, rows: BreakdownRow[], basis: DteBasis | undefined) {
  return rows.map((row) => {
    const key = question.by === 'leg' ? String(Number(row.key) + 1) : row.key
    return { ...row, key: bucketName(question.key, key, basis) }
  })
}

function Broken({
  run,
  view,
  question,
  count,
  suite,
}: {
  run: string
  view: string
  question: EngineQuestion
  count: TradeUnit
  suite: Suite
}) {
  const breakdown = useBreakdown(run, view, question.by, count)
  const found = breakdown.data
  const answered = questionOf(found?.by) ?? question
  const unit = found?.trades_counted === 'positions' ? 'trade' : 'leg'
  const rows = useMemo(() => named(answered, found?.rows ?? [], found?.dte_basis), [answered, found])
  const chart = unit === 'leg' ? answered.chartByLeg : answered.chart
  const drawn = chart === undefined ? null : inSuite(chart, suite.figures)
  if (found !== undefined && found.rows.every((row) => row.key === UNKNOWN)) {
    return <p className={styles.note}>{found.rows.length === 0 ? 'This view has no trade.' : 'Not known for any trade of this run.'}</p>
  }
  return (
    <>
      <ReadFailure what="The answer" query={breakdown} alone={problemsOf} />
      {found && (
        <div className={tabs.stacked}>
          <EngineTable name={answered.name} unit={unit} rows={rows} />
          {drawn !== null ? (
            <AverageChart suite={suite} name={drawn} unit={unit} line={RANGED_LINE} />
          ) : (
            <ChartCard title="Net profit" line={null}>
              <BreakdownBars name={answered.name} rows={rows} />
              <Unbarred rows={rows} unit={unit} />
            </ChartCard>
          )}
        </div>
      )}
    </>
  )
}

function Answered({ question, suite }: { question: AnalysisQuestion; suite: Suite }) {
  const { told } = question
  const kept = suite.tables.includes(told.table)
  const answer = useTable(suite.id, told.table, kept)
  const table = toldTable(answer.data?.rows ?? [], told.breakdown)
  const unit = table.counted === COUNTED_LEGS ? 'leg' : question.unit
  const rows = table.rows.map((row) => ({ ...row, bucket: bucketName(question.key, row.bucket) }))
  const name = inSuite(told.figure, suite.figures) ?? told.figure
  const reading = kept && answer.data === undefined && !answer.isError
  return (
    <div className={tabs.stacked}>
      <ReadFailure what="The answer" query={answer} />
      {rows.length > 0 && <ToldAnswer name={question.name} unit={unit} table={{ ...table, rows }} />}
      <AverageChart suite={suite} name={name} unit={unit} line={reading ? null : table.ranged ? RANGED_LINE : figureLine(name)} />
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
  if (!isEngines(question)) {
    return (
      <Card title={question.name} description={question.about}>
        <Answered question={question} suite={suite} />
      </Card>
    )
  }
  const count = question.legsOnly ? 'legs' : chosen
  return (
    <Card
      title={question.name}
      description={question.about}
      actions={!question.legsOnly && <CountedBy count={count} onCount={setChosen} />}
    >
      <Broken run={run} view={view} question={question} count={count} suite={suite} />
    </Card>
  )
}
