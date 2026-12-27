import styles from '../styles/whatIfTerms.module.css'
import { TERMS } from './terms'

export function Terms({ tab }: { tab: string }) {
  return (
    <details className={styles.terms}>
      <summary>What the words mean</summary>
      <dl>
        {(TERMS[tab] ?? []).map(([term, meaning]) => (
          <div key={term}>
            <dt>{term}</dt>
            <dd>{meaning}</dd>
          </div>
        ))}
      </dl>
    </details>
  )
}
