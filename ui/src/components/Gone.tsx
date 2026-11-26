import { Link } from '@tanstack/react-router'
import { useForgetAddress } from '../pages/shell/addresses'
import { PageHeader } from '../pages/shell/PageHeader'
import styles from '../styles/steady.module.css'

const LISTS = {
  run: ['/runs', 'All runs'],
  sweep: ['/sweeps', 'All sweeps'],
  analysis: ['/analyses', 'All analyses'],
  strategy: ['/strategies', 'All strategies'],
  version: ['/strategies', 'All strategies'],
} as const

export function Gone({ what }: { what: keyof typeof LISTS }) {
  const [list, name] = LISTS[what]
  useForgetAddress()
  const title = `This ${what} is not here`
  return (
    <section className={styles.gone} aria-label={title}>
      <PageHeader title={title} />
      <p role="alert">It was removed, or it is not yours to read.</p>
      <Link to={list} data-variant="secondary">
        {name}
      </Link>
    </section>
  )
}
