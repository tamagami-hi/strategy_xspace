import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { isGone } from '../../api/gone'
import { ACCEPTED_NO_DTE, useCreatePair, useCreateRun } from '../../api/queries/runs'
import { FailedRead } from '../../components/FailedRead'
import { Gone } from '../../components/Gone'
import { PendingHeader } from '../../components/PendingHeader'
import { SectionIndex } from '../../components/SectionIndex'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { PageHeader } from '../shell/PageHeader'
import { kindsTraded } from './planCover'
import { RunFields } from './RunFields'
import {
  BaseViewSection,
  BenchmarkSection,
  DteSection,
  Reasons,
  StartProblems,
  StrategyPicker,
  VersionPicker,
} from './SetupParts'
import { namedPart } from './runBodies'
import { SetupData } from './SetupData'
import { setupEntries, setupMarks } from './setupSections'
import { SplitNotes } from './SplitNotes'
import { StandInNotes, standInsMode } from './StandInNotes'
import { useSetup } from './useSetup'

type Setup = ReturnType<typeof useSetup>

function indexOf(setup: Setup) {
  const { form } = setup
  const benchmark = { text: form.benchmark, problem: setup.benchmark.problem }
  return setupEntries(setupMarks({ reasons: setup.reasons, wrong: setup.wrong, benchmark, dte: setup.dte }), setup.groups)
}

function Setup({ search }: { search: { strategy: string; version?: number } }) {
  const setup = useSetup(search, 'runs')
  const create = useCreateRun()
  const pair = useCreatePair()
  const navigate = useNavigate()
  const { spec, form, range, dte } = setup
  const strategy = setup.strategy.data
  const version = setup.version.data
  if (isGone(setup.trouble)) {
    return <Gone what={isGone(setup.strategy.error) ? 'strategy' : 'version'} />
  }
  if (setup.trouble) {
    return (
      <p role="alert" className={styles.problem}>
        {setup.trouble.message}
      </p>
    )
  }
  if (!spec || !strategy || !version || setup.reading) {
    return <PendingHeader title="Reading the strategy…" actions />
  }
  const namePlaceholder = `${strategy.name}, ${range?.from ?? ''} to ${range?.to ?? ''}`
  function start() {
    const parts = setup.parts()
    if (parts.length === 0 || !strategy || !version) {
      return
    }
    const accepted = dte?.choice === 'continue' ? ACCEPTED_NO_DTE : {}
    const name = form.name.trim() || namePlaceholder
    const bodies = parts.map(({ suffix, fields }) => ({
      strategy_id: strategy.id,
      strategy_version: version.version,
      name: namedPart(name, suffix),
      ...fields,
      benchmark_sharpe: setup.benchmark.value,
      ...accepted,
    }))
    if (bodies.length > 1) {
      pair.mutate(bodies, {
        onSuccess: ({ runs }) => {
          setup.started()
          void navigate({ to: '/compare', search: { runs: runs.map((run) => run.run_id).join(',') } })
        },
      })
      return
    }
    create.mutate(bodies[0], {
      onSuccess: () => {
        setup.started()
        void navigate({ to: '/jobs' })
      },
    })
  }
  return (
    <section className={layout.page} aria-label="Run setup">
      <PageHeader
        title={`Run ${strategy.name}, version ${version.version}`}
        actions={
          <div className={layout.headerActions}>
            <VersionPicker
              versions={strategy.versions}
              version={version.version}
              onVersion={(chosen) => void navigate({ to: '/runs/new', search: { strategy: strategy.id, version: chosen } })}
            />
            <Link to="/sweeps/new" search={{ strategy: strategy.id, version: version.version }} data-variant="secondary">
              Sweep this version instead
            </Link>
          </div>
        }
      />
      <div className={layout.columns}>
        <div className={layout.index}>
          <SectionIndex label="Sections" entries={indexOf(setup)} />
        </div>
        <div className={layout.form}>
          <SetupData setup={setup} spec={spec} withBoth />
          <SplitNotes version={version} range={range} includeUntrusted={form.includeUntrusted} />
          <StandInNotes
            strategy={strategy.id}
            version={version.version}
            range={range}
            mode={standInsMode(setup.data, setup.hybrid)}
            timeframe={setup.timeframe}
            includeUntrusted={form.includeUntrusted}
          />
          <FailedRead what="The brokerage plans" error={setup.plansError} />
          <RunFields
            form={form}
            onChange={setup.onChange}
            plans={setup.plans}
            namePlaceholder={namePlaceholder}
            covering={{ kinds: kindsTraded(spec), range }}
          />
          <BenchmarkSection form={form} onChange={setup.onChange} />
          <BaseViewSection spec={spec} />
          {dte && <DteSection question={dte} />}
          <Reasons reasons={setup.reasons} />
          <StartProblems error={create.error ?? pair.error} />
          <div className={layout.start}>
            <button type="button" data-variant="primary" onClick={start} disabled={!setup.ready || create.isPending || pair.isPending}>
              Start
            </button>
            {setup.closes && <span className={styles.note}>The market is open: the run starts after the close, {setup.closes}</span>}
          </div>
        </div>
      </div>
    </section>
  )
}

export function RunSetupPage() {
  const search = useSearch({ from: '/signed/runs/new' })
  if (search.strategy === '') {
    return (
      <section className={layout.page} aria-label="Run setup">
        <PageHeader title="New run" />
        <StrategyPicker to="/runs/new" />
      </section>
    )
  }
  return <Setup key={`${search.strategy}:${search.version}`} search={search} />
}
