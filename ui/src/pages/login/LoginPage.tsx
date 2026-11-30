import { Link, useNavigate } from '@tanstack/react-router'
import type { FormEvent } from 'react'
import { ApiError } from '../../api/client'
import { useIdentity, useLogin } from '../../api/queries/session'
import styles from '../../styles/login.module.css'
import { field } from '../admin/Problems'
import { AuthCard } from './AuthCard'

export function loginProblem(error: Error) {
  if (error instanceof ApiError && error.code === 'invalid_credentials') {
    return 'The username or password is not right'
  }
  return error.message
}

export function LoginPage() {
  const identity = useIdentity()
  const login = useLogin()
  const navigate = useNavigate()
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const credentials = { username: field(form, 'username'), password: String(form.get('password') ?? '') }
    login.mutate(credentials, { onSuccess: () => navigate({ to: '/' }) })
  }
  const email = identity.data?.access_email
  return (
    <AuthCard label="Sign in" title="Sign in">
      <p className={styles.note}>{email ? `Signed in to Google as ${email}` : 'Not signed in to Google'}</p>
      <form className={styles.form} onSubmit={submit} aria-label="Sign in">
        <label>
          Username
          <input name="username" autoComplete="username" required />
        </label>
        <label>
          Password
          <input name="password" type="password" autoComplete="current-password" required />
        </label>
        <button type="submit" data-variant="primary" disabled={login.isPending}>
          Sign in
        </button>
      </form>
      {login.error && (
        <p role="alert" className={styles.problem}>
          {loginProblem(login.error)}
        </p>
      )}
      <p className={styles.docs}>
        <Link to="/docs">Read the docs</Link> without signing in
      </p>
    </AuthCard>
  )
}
