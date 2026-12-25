import { useNavigate, useSearch } from '@tanstack/react-router'
import { isGone } from '../../api/gone'
import { ACCEPTED_NO_DTE } from '../../api/queries/runs'
import { useCreateSweep, useLifetimeTrials } from '../../api/queries/sweeps'
import type { SetupSpec } from '../../api/types/runs'
import { Gone } from '../../components/Gone'
import { PendingHeader } from '../../components/PendingHeader'
import { SectionIndex } from '../../components/SectionIndex'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { kindsTraded } from '../runs/planCover'
import { RunFields } from '../runs/RunFields'
import { SetupData } from '../runs/SetupData'
import { SetupProblems } from '../runs/SetupSection'
import { SplitNotes } from '../runs/SplitNotes'
import { StandInNotes, standInsMode } from '../runs/StandInNotes'
import {
  BaseViewSection,
  DteSection,
  Reasons,
  StartProblems,
  StrategyPicker,
  VersionPicker,
} from '../runs/SetupParts'
import { setupKey, useSetup } from '../runs/useSetup'
import { useKept } from '../shell/kept'
import { PageHeader } from '../shell/PageHeader'
import { planOf } from './parameters'
import { LifetimeWarning, ParametersSection, SearchSection, WalkForwardSection } from './SweepFields'
import { EMPTY_SWEEP, type SweepForm, embargoOf, searchFields, sweepProblems, trialText, usableDays } from './sweepForm'
import { sweepEntries } from './sweepSections'
import { ReadFailure } from '../../components/ReadFailure'

function Setup({ search }: { search: { strategy: string; version?: number } }) {
  const setup = useSetup(search, 'sweeps')
  const lifetime = useLifetimeTrials(search.strategy)
  const create = useCreateSweep()
  const navigate = useNavigate()
  const [form, setForm] = useKept<SweepForm>(`${setupKey('sweeps', search)}:search`, EMPTY_SWEEP)
  const onChange = (change: Partial<SweepForm>) => setForm((current) => ({ ...current, ...change }))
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
  if (!setup.spec || !strategy || !version || setup.reading) {
    return <PendingHeader title="Reading the strategy…" actions />
  }
  const spec: SetupSpec = setup.spec
  const plan = planOf(spec)
  const perSecond = setup.data === 'seconds' && !setup.hybrid
  const days = perSecond ? usableDays(setup.found.instruments, setup.form.includeUntrusted) : null
  const embargo = embargoOf(spec.strategy_type)
  const problems = sweepProblems(form, plan, days, embargo)
  const entries = sweepEntries(
    { reasons: setup.reasons, wrong: setup.wrong, dte: setup.dte },
    setup.groups,
    { form, plan, days, embargo },
  )
  const namePlaceholder = `${strategy.name} sweep, ${setup.range?.from ?? ''} to ${setup.range?.to ?? ''}`
  function start() {
    const fields = setup.parts()[0]?.fields
    if (!fields || !strategy || !version) {
      return
    }
    const body = {
      strategy_id: strategy.id,
      strategy_version: version.version,
      name: setup.form.name.trim() || namePlaceholder,
      ...fields,
      ...searchFields(form),
      ...(setup.dte?.choice === 'continue' ? ACCEPTED_NO_DTE : {}),
    }
    create.mutate(body, {
      onSuccess: () => {
        setup.started()
        void navigate({ to: '/jobs' })
      },
    })
  }
  return (
    <section className={layout.page} aria-label="Sweep setup">
      <PageHeader
        title={`Sweep ${strategy.name}, version ${version.version}`}
        actions={
          <VersionPicker
            versions={strategy.versions}
            version={version.version}
            onVersion={(chosen) => void navigate({ to: '/sweeps/new', search: { strategy: strategy.id, version: chosen } })}
          />
        }
      />
      <div className={layout.columns}>
        <div className={layout.index}>
          <SectionIndex label="Sections" entries={entries} />
        </div>
        <div className={layout.form}>
          <SetupData setup={setup} spec={spec} withBoth={false} />
          <SplitNotes version={version} range={setup.range} includeUntrusted={setup.form.includeUntrusted} />
          <StandInNotes
            strategy={strategy.id}
            version={version.version}
            range={setup.range}
            mode={standInsMode(setup.data, setup.hybrid)}
            timeframe={setup.timeframe}
            includeUntrusted={setup.form.includeUntrusted}
          />
          <RunFields
            form={setup.form}
            onChange={setup.onChange}
            plans={setup.plans}
            namePlaceholder={namePlaceholder}
            covering={{ kinds: kindsTraded(spec), range: setup.range }}
          />
          <BaseViewSection spec={spec} />
          {setup.dte && <DteSection question={setup.dte} />}
          <ParametersSection plan={plan} />
          <SearchSection form={form} onChange={onChange} trials={trialText(form, plan, days, embargo)}>
            <ReadFailure what="The lifetime trial count" query={lifetime} />
            <LifetimeWarning trials={lifetime.data} />
          </SearchSection>
          <WalkForwardSection form={form} onChange={onChange} embargo={embargo} />
          <Reasons reasons={setup.reasons} />
          {problems.length > 0 && (
            <SetupProblems>
              <ul aria-label="Why the sweep cannot start">
                {problems.map((problem) => (
                  <li key={problem}>{problem}</li>
                ))}
              </ul>
            </SetupProblems>
          )}
          <StartProblems error={create.error} />
          <div className={layout.start}>
            <button
              type="button"
              data-variant="primary"
              onClick={start}
              disabled={!setup.ready || problems.length > 0 || create.isPending}
            >
              Start
            </button>
            {setup.closes && <span className={styles.note}>The market is open: the sweep starts after the close, {setup.closes}</span>}
          </div>
        </div>
      </div>
    </section>
  )
}

export function SweepSetupPage() {
  const search = useSearch({ from: '/signed/sweeps/new' })
  if (search.strategy === '') {
    return (
      <section className={layout.page} aria-label="Sweep setup">
        <PageHeader title="New sweep" />
        <StrategyPicker to="/sweeps/new" />
      </section>
    )
  }
  return <Setup key={`${search.strategy}:${search.version}`} search={search} />
}
