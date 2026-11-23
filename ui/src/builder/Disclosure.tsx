import { type ReactNode, useId, useState } from 'react'
import { ChevronDownIcon } from '../components/icons'
import styles from '../styles/builder.module.css'

export function MoreOptions({
  holds,
  isSet,
  says = [],
  children,
}: {
  holds: string
  isSet: boolean
  says?: readonly string[]
  children: ReactNode
}) {
  const [chosen, setChosen] = useState<boolean | null>(null)
  const id = useId()
  const open = chosen ?? isSet
  return (
    <div className={styles.more}>
      <button
        type="button"
        data-variant="ghost"
        className={styles.moreButton}
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setChosen(!open)}
      >
        More options: {holds}
        <ChevronDownIcon />
      </button>
      {!open && says.length > 0 && <p className={styles.note}>Set here: {says.join('; ')}.</p>}
      <div id={id} className={styles.moreBody} hidden={!open}>
        {children}
      </div>
    </div>
  )
}

export function HelpLine({ about, short, rest }: { about: string; short: string; rest: string }) {
  const [open, setOpen] = useState(false)
  const id = useId()
  return (
    <div className={styles.help}>
      <p className={styles.note}>
        {short}{' '}
        <button
          type="button"
          data-variant="ghost"
          className={styles.helpButton}
          aria-label={`More about ${about}`}
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen(!open)}
        >
          ?
        </button>
      </p>
      <p id={id} className={styles.note} hidden={!open}>
        {rest}
      </p>
    </div>
  )
}
