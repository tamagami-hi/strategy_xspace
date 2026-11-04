import { useState } from 'react'
import styles from '../../styles/builder.module.css'

export function Confirm({
  action,
  question,
  yes,
  onYes,
  disabled = false,
}: {
  action: string
  question: string
  yes: string
  onYes: () => void
  disabled?: boolean
}) {
  const [asking, setAsking] = useState(false)
  if (!asking) {
    return (
      <button type="button" disabled={disabled} onClick={() => setAsking(true)}>
        {action}
      </button>
    )
  }
  return (
    <div className={styles.confirm}>
      <p>{question}</p>
      <button
        type="button"
        onClick={() => {
          setAsking(false)
          onYes()
        }}
      >
        {yes}
      </button>
      <button type="button" onClick={() => setAsking(false)}>
        Keep it
      </button>
    </div>
  )
}
