import { useNavigate, useSearch } from '@tanstack/react-router'
import { useState } from 'react'
import { ACCEPTED_NO_DTE } from '../../api/queries/runs'
import { useCreateSweep, useLifetimeTrials } from '../../api/queries/sweeps'
import type { SetupSpec } from '../../api/types/runs'
import { FailedRead } from '../../components/FailedRead'
import styles from '../../styles/runs.module.css'
import { RunFields } from '../runs/RunFields'
import {
  BaseViewSection,
  DteSection,
  RangeSection,
  Reasons,
  StartProblems,
  StrategyPicker,
  VersionPicker,
} from '../runs/SetupParts'
import { useSetup } from '../runs/useSetup'
import { planOf } from './parameters'
import { LifetimeWarning, ParametersSection, SearchSection, WalkForwardSection } from './SweepFields'
import { EMPTY_SWEEP, type SweepForm, embargoOf, searchFields, sweepProblems, trialText, usableDays } from './sweepForm'

function Setup({ search }: { search: { strategy: string; version?: number } }) {
  const setup = useSetup(search)
  const lifetime = useLifetimeTrials(search.strategy)
  const create = useCreateSweep()
  const navigate = useNavigate()
  const [form, setForm] = useState<SweepForm>(EMPTY_SWEEP)
  const onChange = (change: Partial<SweepForm>) => setForm((current) => ({ ...current, ...change }))
  const strategy = setup.strategy.data
  const version = setup.version.data
  if (setup.trouble) {
    return (
      <p role="alert" className={styles.problem}>
        {setup.trouble.message}
      </p>
    )
  }
  if (!setup.spec || !strategy || !version) {
    return <p className={styles.note}>Reading the strategy…</p>
  }
  const spec: SetupSpec = setup.spec
  const plan = planOf(spec)
  const days = usableDays(setup.found.instruments, setup.form.includeUntrusted)
  const embargo = embargoOf(spec.strategy_type)
  const problems = sweepProblems(form, plan, days, embargo)
  const namePlaceholder = `${strategy.name} sweep, ${setup.range?.from ?? ''} to ${setup.range?.to ?? ''}`
  function start() {
    const fields = setup.fields()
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
    create.mutate(body, { onSuccess: () => void navigate({ to: '/jobs' }) })
  }
  return (
    <section className={styles.setup} aria-label="Sweep setup">
      <h2>
        Sweep {strategy.name}, version {version.version}
      </h2>
      <VersionPicker
        versions={strategy.versions}
        version={version.version}
        onVersion={(chosen) => void navigate({ to: '/sweeps/new', search: { strategy: strategy.id, version: chosen } })}
      />
      <RangeSection spec={spec} form={setup.form} onChange={setup.onChange} range={setup.range} found={setup.found} />
      <RunFields form={setup.form} onChange={setup.onChange} plans={setup.plans} namePlaceholder={namePlaceholder} />
      <BaseViewSection spec={spec} />
      <ParametersSection plan={plan} />
      <SearchSection form={form} onChange={onChange} trials={trialText(form, plan, days, embargo)} />
      <WalkForwardSection form={form} onChange={onChange} embargo={embargo} />
      <FailedRead what="The lifetime trial count" error={lifetime.error} />
      <LifetimeWarning trials={lifetime.data} />
      {setup.dte && <DteSection question={setup.dte} />}
      <Reasons reasons={setup.reasons} />
      {problems.length > 0 && (
        <ul className={styles.reasons} aria-label="Why the sweep cannot start">
          {problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
      <div className={styles.row}>
        <button type="button" onClick={start} disabled={!setup.ready || problems.length > 0 || create.isPending}>
          Start
        </button>
        {setup.closes && <span className={styles.note}>The market is open: the sweep starts after the close, {setup.closes}</span>}
      </div>
      <StartProblems error={create.error} />
    </section>
  )
}

export function SweepSetupPage() {
  const search = useSearch({ from: '/signed/sweeps/new' })
  if (search.strategy === '') {
    return (
      <section className={styles.setup} aria-label="Sweep setup">
        <h2>New sweep</h2>
        <StrategyPicker to="/sweeps/new" />
      </section>
    )
  }
  return <Setup key={`${search.strategy}:${search.version}`} search={search} />
}
