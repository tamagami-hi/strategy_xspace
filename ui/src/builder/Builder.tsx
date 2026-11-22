import { type ReactNode, useId } from 'react'
import { isFirstRead } from '../api/queries/firstRead'
import { useUnderlyings } from '../api/queries/strategies'
import type { Problem } from '../api/types'
import { SectionIndex } from '../components/SectionIndex'
import notes from '../styles/builder.module.css'
import styles from '../styles/builderLayout.module.css'
import { BuilderForm, type FormProps } from './BuilderForm'
import type { Draft } from './draft'
import { sectionId } from './fields'
import { inPlainWords } from './plainWords'
import { SECTIONS, sectionMark } from './sections'

function indexOf(ids: string, draft: Draft, issues: readonly Problem[]) {
  return SECTIONS.map((section) => ({
    id: sectionId(ids, section.key),
    title: section.title,
    mark: sectionMark(section, draft, issues),
  }))
}

export function PlainWords({ draft }: { draft: Draft }) {
  return (
    <div className={styles.plainWords}>
      <h2>In plain words</h2>
      <p>{inPlainWords(draft).join(' ')}</p>
    </div>
  )
}

export function Summary({ draft, verdict, actions }: { draft: Draft; verdict: ReactNode; actions: ReactNode }) {
  return (
    <aside aria-label="Summary" className={styles.summary}>
      <PlainWords draft={draft} />
      <div className={styles.verdict}>{verdict}</div>
      <div className={styles.summaryActions}>{actions}</div>
    </aside>
  )
}

export function Builder({ summary, below, ...props }: FormProps & { summary: ReactNode; below?: ReactNode }) {
  const ids = useId()
  const catalogue = useUnderlyings()
  if (isFirstRead(catalogue)) {
    return <p className={notes.note}>Reading what can be backtested…</p>
  }
  return (
    <div className={styles.builder}>
      <div className={styles.indexColumn}>
        <SectionIndex label="Sections" entries={indexOf(ids, props.draft, props.issues)} />
      </div>
      <div className={styles.formColumn}>
        <BuilderForm {...props} sectionIds={ids} />
        {below}
      </div>
      {summary}
    </div>
  )
}
