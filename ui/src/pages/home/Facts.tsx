import { Link } from '@tanstack/react-router'
import styles from '../../styles/home.module.css'

export type FactPage = '/admin/users' | '/admin/usage' | '/admin/storage' | '/admin/rates' | '/admin/health'

export interface Fact {
  label: string
  value: string
  to?: FactPage
  tone?: 'unknown' | 'problem'
}

export function Facts({ label, facts }: { label: string; facts: readonly Fact[] }) {
  return (
    <dl className={styles.facts} aria-label={label}>
      {facts.map((fact) => (
        <div key={fact.label}>
          <dt>{fact.to ? <Link to={fact.to}>{fact.label}</Link> : fact.label}</dt>
          <dd data-tone={fact.tone}>{fact.value}</dd>
        </div>
      ))}
    </dl>
  )
}
