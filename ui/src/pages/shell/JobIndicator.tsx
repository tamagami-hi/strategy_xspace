import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect } from 'react'
import { jobsKey, useJobs } from '../../api/queries/runs'
import { marketStatusKey } from '../../api/queries/session'
import { openStream } from '../../api/sse'
import styles from '../../styles/shell.module.css'

const REFRESH_MS = 1_000

function useJobStream() {
  const client = useQueryClient()
  useEffect(() => {
    let waiting: ReturnType<typeof setTimeout> | null = null
    const refresh = () => {
      waiting = null
      void client.invalidateQueries({ queryKey: jobsKey })
      void client.invalidateQueries({ queryKey: marketStatusKey })
      void client.invalidateQueries({ queryKey: ['runs'] })
    }
    const close = openStream('/api/v1/jobs/stream', {
      job: () => {
        waiting ??= setTimeout(refresh, REFRESH_MS)
      },
    })
    return () => {
      close()
      if (waiting !== null) {
        clearTimeout(waiting)
      }
    }
  }, [client])
}

export function JobIndicator() {
  useJobStream()
  const jobs = useJobs()
  const rows = jobs.data?.items ?? []
  const running = rows.filter((job) => job.status === 'running' || job.status === 'claimed').length
  const queued = rows.filter((job) => job.status === 'queued').length
  const parts = [running > 0 && `${running} running`, queued > 0 && `${queued} queued`].filter(Boolean)
  if (parts.length === 0) {
    return null
  }
  return (
    <Link to="/jobs" className={styles.jobs}>
      {parts.join(', ')}
    </Link>
  )
}
