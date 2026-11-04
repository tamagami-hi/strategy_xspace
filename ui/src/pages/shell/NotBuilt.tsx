import styles from '../../styles/home.module.css'

export function NotBuilt({ title }: { title: string }) {
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <p className={styles.note}>This page is not built yet.</p>
    </section>
  )
}
