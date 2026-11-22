import { Link, useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { useStrategyAccess, useStrategyDetail } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { PendingHeader } from '../../components/PendingHeader'
import { Tabs } from '../../components/Tabs'
import { istDateTime } from '../../format/time'
import styles from '../../styles/builder.module.css'
import { adminNote } from '../shell/readOnly'
import { DefinitionTab } from './Definition'
import { HoldoutPanel } from './HoldoutPanel'
import { GiveCopy } from './StrategyActions'
import { StrategyHeader } from './StrategyHeader'
import { StrategyWork } from './StrategyWork'
import { failedFirst } from '../../components/ReadFailure'
import { ReadAgain } from '../../components/ReadAgain'

type StrategyTab = 'definition' | 'versions' | 'runs' | 'holdout' | 'sharing'

const TABS: readonly (readonly [StrategyTab, string])[] = [
  ['definition', 'Definition'],
  ['versions', 'Versions'],
  ['runs', 'Runs'],
  ['holdout', 'Hold-out'],
  ['sharing', 'Sharing'],
]

function Versions({ detail, shown }: { detail: StrategyFull; shown: number }) {
  return (
    <ul className={styles.versions} aria-label="Versions">
      {detail.versions.map(({ version, created_ts: created }) => (
        <li key={version}>
          <Link
            to="/strategies/$id/v/$version"
            params={{ id: detail.id, version: String(version) }}
            aria-current={version === shown ? 'page' : undefined}
          >
            Version {version}
          </Link>{' '}
          <span className={styles.note}>{istDateTime(created)}</span>
        </li>
      ))}
    </ul>
  )
}

function Sharing({ detail, shown, owner }: { detail: StrategyFull; shown: number; owner: boolean }) {
  return owner ? (
    <GiveCopy key={shown} detail={detail} version={shown} />
  ) : (
    <p className={styles.note}>Only its owner gives copies.</p>
  )
}

function Shown({ detail, shown }: { detail: StrategyFull; shown: number }) {
  const access = useStrategyAccess(detail.id, detail.owner_username)
  const owner = access === 'owner'
  const [tab, setTab] = useState<StrategyTab>('definition')
  return (
    <>
      <StrategyHeader detail={detail} shown={shown} owner={owner} checking={access === 'checking'} />
      {access === 'admin' && <p className={styles.note}>{adminNote(detail.owner_username, 'strategy')}</p>}
      <Tabs label="The strategy" tabs={TABS} chosen={tab} onChoose={setTab}>
        {tab === 'definition' && <DefinitionTab key={shown} detail={detail} shown={shown} canEdit={owner} />}
        {tab === 'versions' && <Versions detail={detail} shown={shown} />}
        {tab === 'runs' && <StrategyWork id={detail.id} />}
        {tab === 'holdout' && <HoldoutPanel key={shown} detail={detail} version={shown} canChange={owner} />}
        {tab === 'sharing' && <Sharing detail={detail} shown={shown} owner={owner} />}
      </Tabs>
    </>
  )
}

export function StrategyPage() {
  const { id = '', version } = useParams({ strict: false })
  const detail = useStrategyDetail(id)
  return (
    <section className={styles.page} aria-label="Strategy">
      {detail.isPending && <PendingHeader title="Reading the strategy…" actions />}
      {failedFirst(detail) ? <Refusal error={detail.error} /> : <ReadAgain what="The strategy" query={detail} />}
      {detail.data && (
        <Shown detail={detail.data} shown={version === undefined ? detail.data.latest_version : Number(version)} />
      )}
    </section>
  )
}
