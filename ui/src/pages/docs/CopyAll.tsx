import { useEffect, useRef, useState } from 'react'
import styles from '../../styles/docs.module.css'
import { REFUSED, copiedText, copyText } from './clipboard'

export const COPIED_FOR_MS = 2_000

export function CopyAll({ text }: { text: string }) {
  const [said, setSaid] = useState('')
  const [copied, setCopied] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  async function copy() {
    const done = await copyText(text, styles.copySource)
    clearTimeout(timer.current)
    setSaid(done ? copiedText(text) : REFUSED)
    setCopied(done)
    if (done) {
      timer.current = setTimeout(() => setCopied(false), COPIED_FOR_MS)
    }
  }
  return (
    <>
      <p role="status" aria-live="polite" className={styles.copyStatus}>
        {said}
      </p>
      <button type="button" data-variant="primary" className={styles.copyButton} onClick={copy}>
        {copied ? 'Copied' : 'Copy all'}
      </button>
    </>
  )
}
