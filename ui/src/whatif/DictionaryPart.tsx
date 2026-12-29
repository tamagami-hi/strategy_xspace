import styles from '../styles/whatIfTime.module.css'
import terms from '../styles/whatIfTerms.module.css'
import { DICTIONARY } from './terms'

export function DictionaryPart() {
  return (
    <div className={styles.part}>
      {DICTIONARY.map(([tab, words]) => (
        <section key={tab} aria-label={tab} className={styles.block}>
          <h3>{tab}</h3>
          <dl className={terms.terms}>
            {words.map(([term, meaning]) => (
              <div key={term}>
                <dt>{term}</dt>
                <dd>{meaning}</dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </div>
  )
}
