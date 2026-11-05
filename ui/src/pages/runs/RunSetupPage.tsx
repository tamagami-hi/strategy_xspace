import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { ACCEPTED_NO_DTE, useCreateRun } from '../../api/queries/runs'
import { FailedRead } from '../../components/FailedRead'
import styles from '../../styles/runs.module.css'
import { RunFields } from './RunFields'
import {
  BaseViewSection,
  BenchmarkSection,
  DteSection,
  RangeSection,
  Reasons,
  StartProblems,
  StrategyPicker,
  VersionPicker,
} from './SetupParts'
import { useSetup } from './useSetup'

function Setup({ search }: { search: { strategy: string; version?: number } }) {
  const setup = useSetup(search)
  const create = useCreateRun()
  const navigate = useNavigate()
  const { spec, form, range, dte } = setup
  const strategy = setup.strategy.data
  const version = setup.version.data
  if (setup.trouble) {
    return (
      <p role="alert" className={styles.problem}>
        {setup.trouble.message}
      </p>
    )
  }
  if (!spec || !strategy || !version) {
    return <p className={styles.note}>Reading the strategy…</p>
  }
  const namePlaceholder = `${strategy.name}, ${range?.from ?? ''} to ${range?.to ?? ''}`
  function start() {
    const fields = setup.fields()
    if (!fields || !strategy || !version) {
      return
    }
    const accepted = dte?.choice === 'continue' ? ACCEPTED_NO_DTE : {}
    const body = {
      strategy_id: strategy.id,
      strategy_version: version.version,
      name: form.name.trim() || namePlaceholder,
      ...fields,
      benchmark_sharpe: setup.benchmark.value,
      ...accepted,
    }
    create.mutate(body, { onSuccess: () => void navigate({ to: '/jobs' }) })
  }
  return (
    <section className={styles.setup} aria-label="Run setup">
      <h2>
        Run {strategy.name}, version {version.version}
      </h2>
      <VersionPicker
        versions={strategy.versions}
        version={version.version}
        onVersion={(chosen) => void navigate({ to: '/runs/new', search: { strategy: strategy.id, version: chosen } })}
      />
      <Link to="/sweeps/new" search={{ strategy: strategy.id, version: version.version }}>
        Sweep this version instead
      </Link>
      <RangeSection spec={spec} form={form} onChange={setup.onChange} range={range} found={setup.found} />
      <FailedRead what="The brokerage plans" error={setup.plansError} />
      <RunFields form={form} onChange={setup.onChange} plans={setup.plans} namePlaceholder={namePlaceholder} />
      <BenchmarkSection form={form} onChange={setup.onChange} />
      <BaseViewSection spec={spec} />
      {dte && <DteSection question={dte} />}
      <Reasons reasons={setup.reasons} />
      <div className={styles.row}>
        <button type="button" onClick={start} disabled={!setup.ready || create.isPending}>
          Start
        </button>
        {setup.closes && <span className={styles.note}>The market is open: the run starts after the close, {setup.closes}</span>}
      </div>
      <StartProblems error={create.error} />
    </section>
  )
}

export function RunSetupPage() {
  const search = useSearch({ from: '/signed/runs/new' })
  if (search.strategy === '') {
    return (
      <section className={styles.setup} aria-label="Run setup">
        <h2>New run</h2>
        <StrategyPicker to="/runs/new" />
      </section>
    )
  }
  return <Setup key={`${search.strategy}:${search.version}`} search={search} />
}
