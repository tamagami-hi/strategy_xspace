import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { ApiError } from '../../api/client'
import { useCompare } from '../../api/queries/analyses'
import { useAdjustments, useRun } from '../../api/queries/results'
import { useRunList } from '../../api/queries/runs'
import type { ComparedRun, Comparison } from '../../api/types/analyses'
import { Choose } from '../../builder/fields'
import { CompareEquity } from '../../charts/CompareEquity'
import { Card, Chip } from '../../components/Card'
import { FailedRead } from '../../components/FailedRead'
import { ReadFailure } from '../../components/ReadFailure'
import { causesOf, undefinedWhy } from '../../format/causes'
import { tradeUnit, tradesText } from '../../format/positions'
import { UNDEFINED } from '../../format/undefinedFor'
import { isOpen, metricOf, valueText } from '../../results/Tiles'
import { correlationText, pairsOf } from '../../results/correlation'
import { settingsText, withChoice } from '../../results/panelState'
import { TRADE_FIGURES } from '../../results/tips'
import styles from '../../styles/results.module.css'
import { problemsOf } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'
import { useKept } from '../shell/kept'
import { CompareSharpe } from './CompareSharpe'
import { OnlyIn, Waiting, useFinished } from './CompareWait'

const MAX_RUNS = 6
const PAIR = 2
const REMOVED_RUN = 'a run since removed'
const READING_RUN = 'a run, being read'
const UNREAD_RUN = 'a run not read'
const NOT_FOUND = 404

const HEADLINE = [
  ['net_pnl', 'Net P&L'],
  ['gross_pnl', 'Gross P&L'],
  ['trades', 'Trades'],
  ['days_total', 'Days covered'],
  ['days_traded', 'Days traded'],
  ['pi', 'Share of days traded'],
  ['win_rate', 'Win rate'],
  ['avg_win', 'Average win'],
  ['avg_loss', 'Average loss'],
  ['best_day', 'Best day'],
  ['worst_day', 'Worst day'],
  ['max_drawdown', 'Maximum drawdown'],
  ['max_drawdown_trading_days', 'Drawdown, trading days'],
  ['max_drawdown_calendar_days', 'Drawdown, calendar days'],
  ['sharpe', 'Sharpe'],
  ['calmar', 'Calmar'],
  ['psr_0', 'Probabilistic Sharpe'],
  ['min_trl', 'Minimum track record'],
] as const

export function compareIds(runs: string | undefined) {
  const named = (runs ?? '').split(',').map((id) => id.trim())
  const ids = [...new Set(named.filter((id) => id !== ''))]
  return { ids: ids.slice(0, MAX_RUNS), leftOut: Math.max(ids.length - MAX_RUNS, 0) }
}

function ViewChooser({ id, chosen, onChoose }: { id: string; chosen: string | undefined; onChoose: (view: string) => void }) {
  const run = useRun(id)
  const adjustments = useAdjustments(id, true)
  const listed = useRunList().data?.find((each) => each.id === id)?.name
  if (!run.data) {
    return <FailedRead what={listed ?? 'A run picked'} error={run.error} />
  }
  const rows = adjustments.data?.items ?? []
  return (
    <Choose
      label={run.data.name}
      value={chosen ?? run.data.current_adjustment_id ?? 'base'}
      options={[['base', 'Base view'], ...rows.map((row) => [row.adjustment_id, settingsText(withChoice(row), row.metrics.labels)] as const)]}
      onChange={onChoose}
    />
  )
}

function columnName(run: ComparedRun) {
  return `${run.name}, ${run.view === 'base' ? 'base view' : 'an adjustment'}`
}

function cell(run: ComparedRun, key: string) {
  const metric = metricOf(run.metrics, key)
  if (!metric) {
    return ''
  }
  const why = undefinedWhy(key, metric, run.unknown)
  const cause = why ?? (isOpen(metric) ? (metric.cause ?? causesOf(run.unknown, key)) : null)
  const shown = key === 'trades' ? tradesText({ ...run.metrics, trades: metric }) : valueText(metric)
  const unit = TRADE_FIGURES.has(key) && key !== 'trades' ? `by ${tradeUnit(run.metrics) === 'positions' ? 'position' : 'leg'}` : null
  return (
    <>
      {why === null ? shown : UNDEFINED}
      {unit && <span className={styles.cause}>{unit}</span>}
      {cause && <span className={styles.cause}>{cause}</span>}
    </>
  )
}

function HeadlineTable({ runs }: { runs: ComparedRun[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label="Headline metrics" className={styles.metrics}>
        <thead>
          <tr>
            <th>Metric</th>
            {runs.map((run) => (
              <th key={run.run_id}>{columnName(run)}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {HEADLINE.map(([key, label]) => (
            <tr key={key}>
              <td>{label}</td>
              {runs.map((run) => (
                <td key={run.run_id} data-figure>
                  {cell(run, key)}
                </td>
              ))}
            </tr>
          ))}
          <tr>
            <td>Labels</td>
            {runs.map((run) => (
              <td key={run.run_id}>{run.metrics.labels.join('; ')}</td>
            ))}
          </tr>
        </tbody>
      </table>
    </div>
  )
}

function CorrelationTable({ comparison }: { comparison: Comparison }) {
  return (
    <div className={styles.wide}>
      <table aria-label="Daily P&L correlation" className={styles.metrics}>
        <thead>
          <tr>
            <th>Pair</th>
            <th>Correlation of daily P&L</th>
            <th>Shared days</th>
          </tr>
        </thead>
        <tbody>
          {pairsOf(comparison).map((pair) => (
            <tr key={pair.names}>
              <td>{pair.names}</td>
              <td data-figure>{correlationText(pair)}</td>
              <td data-figure>{pair.n}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

function Compared({ ids }: { ids: string[] }) {
  const [views, setViews] = useKept<Readonly<Record<string, string>>>('compare:views', {})
  const chosen = Object.fromEntries(ids.flatMap((id) => (views[id] === undefined ? [] : [[id, views[id]]])))
  const finished = useFinished(ids)
  const compare = useCompare(ids, chosen, finished.ready)
  return (
    <>
      <div className={styles.controls}>
        {ids.map((id) => (
          <ViewChooser
            key={id}
            id={id}
            chosen={chosen[id]}
            onChoose={(view) => setViews((current) => ({ ...current, [id]: view }))}
          />
        ))}
      </div>
      <Waiting runs={finished.waiting} />
      <ReadFailure what="The comparison" query={compare} alone={problemsOf} />
      {compare.data && (
        <>
          <Card title="Headline metrics" label="The headline metrics">
            <HeadlineTable runs={compare.data.runs} />
          </Card>
          <OnlyIn comparison={compare.data} />
          <div className={styles.charts}>
            <Card title="Equity" description="Each run's net P&L added up over the range.">
              <CompareEquity comparison={compare.data} />
            </Card>
            <Card title="Correlation" description="How the runs' daily P&L moved together.">
              <CorrelationTable comparison={compare.data} />
            </Card>
          </div>
        </>
      )}
      {ids.length === PAIR && <CompareSharpe key={ids.join(' ')} first={ids[0]} second={ids[1]} />}
    </>
  )
}

function PickedRun({ id, listed, onRemove }: { id: string; listed: string | undefined; onRemove: () => void }) {
  const run = useRun(id)
  const gone = run.error instanceof ApiError && run.error.status === NOT_FOUND
  const name = listed ?? run.data?.name ?? (gone ? REMOVED_RUN : run.isError ? UNREAD_RUN : READING_RUN)
  return <Chip label={name} onRemove={onRemove} />
}

function RunPicker({ ids }: { ids: string[] }) {
  const navigate = useNavigate()
  const runs = useRunList()
  const finished = (runs.data ?? []).filter((run) => run.status === 'done')
  const choose = (next: string[]) => void navigate({ to: '/compare', search: { runs: next.length > 0 ? next.join(',') : undefined } })
  const left = finished.filter((run) => !ids.includes(run.id))
  return (
    <div role="group" aria-label="The runs compared" className={styles.toolbar}>
      {ids.map((id) => (
        <PickedRun
          key={id}
          id={id}
          listed={finished.find((run) => run.id === id)?.name}
          onRemove={() => choose(ids.filter((each) => each !== id))}
        />
      ))}
      <label className={styles.pickRun}>
        Add a run
        <select
          value=""
          disabled={ids.length >= MAX_RUNS || left.length === 0}
          onChange={(event) => event.target.value && choose([...ids, event.target.value])}
        >
          <option value="">{ids.length >= MAX_RUNS ? 'six runs chosen' : 'choose a finished run'}</option>
          {left.map((run) => (
            <option key={run.id} value={run.id}>
              {run.name}
            </option>
          ))}
        </select>
      </label>
      <ReadFailure what="The runs" query={runs} />
    </div>
  )
}

export function ComparePage() {
  const { runs } = useSearch({ from: '/signed/compare' })
  const { ids, leftOut } = compareIds(runs)
  return (
    <section aria-label="Compare" className={styles.page}>
      <PageHeader title="Compare" meta={<span>Up to six finished runs, each under the view chosen for it</span>} />
      <RunPicker ids={ids} />
      {leftOut > 0 && <p className={styles.note}>Compare holds six runs: {leftOut} left out.</p>}
      {ids.length > 1 ? (
        <Compared ids={ids} />
      ) : (
        <p className={styles.note}>
          Compare needs at least two runs: add them above, or tick them on <Link to="/runs">the run list</Link>.
        </p>
      )}
    </section>
  )
}
