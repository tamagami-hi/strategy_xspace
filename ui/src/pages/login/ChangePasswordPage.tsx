import { useNavigate } from '@tanstack/react-router'
import { type FormEvent, useState } from 'react'
import { useChangePassword } from '../../api/queries/session'
import styles from '../../styles/login.module.css'
import { AuthCard } from './AuthCard'

export function ChangePasswordPage() {
  const change = useChangePassword()
  const navigate = useNavigate()
  const [differ, setDiffer] = useState(false)
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const text = (name: string) => String(form.get(name) ?? '')
    if (text('new_password') !== text('repeated')) {
      setDiffer(true)
      return
    }
    setDiffer(false)
    change.mutate(
      { current_password: text('current_password'), new_password: text('new_password') },
      { onSuccess: () => navigate({ to: '/' }) },
    )
  }
  const problem = differ ? 'The two new passwords differ' : change.error?.message
  return (
    <AuthCard label="Change the password" title="Change your password">
      <form className={styles.form} onSubmit={submit} aria-label="Change your password">
        <label>
          Current password
          <input name="current_password" type="password" autoComplete="current-password" required />
        </label>
        <label>
          New password
          <input name="new_password" type="password" autoComplete="new-password" required />
        </label>
        <label>
          New password again
          <input name="repeated" type="password" autoComplete="new-password" required />
        </label>
        <button type="submit" data-variant="primary" disabled={change.isPending}>
          Change the password
        </button>
      </form>
      {problem && (
        <p role="alert" className={styles.problem}>
          {problem}
        </p>
      )}
    </AuthCard>
  )
}
