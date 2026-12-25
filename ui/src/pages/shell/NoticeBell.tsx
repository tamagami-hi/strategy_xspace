import { useQueryClient } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { lotRisesKey, stockSplitsKey, useMe } from '../../api/queries/admin'
import { useMarkAllRead, useMarkRead, useNotices } from '../../api/queries/sharing'
import type { Notice } from '../../api/types/sharing'
import { Menu, type MenuItem } from '../../components/Menu'
import { BellIcon } from '../../components/icons'
import { istDateTime } from '../../format/time'
import styles from '../../styles/shell.module.css'
import { adminPageAt } from '../admin/adminPages'
import { noticeLink, noticeText } from './noticeText'
import { type Task, tasksOf } from './toDo'

const MOST_SHOWN = 99

function countText(waiting: number) {
  return waiting > MOST_SHOWN ? `${MOST_SHOWN}+` : String(waiting)
}

function bellLabel(tasks: number, unread: number) {
  const counts = [tasks > 0 && `${tasks} to do`, unread > 0 && `${unread} unread`].filter((each) => each !== false)
  return counts.length === 0 ? 'Notifications' : `Notifications: ${counts.join(', ')}`
}

function emptyLine(fetched: boolean, error: Error | null) {
  if (error) {
    return `The notifications cannot be read: ${error.message}`
  }
  return fetched ? 'Nothing is shared with you yet' : 'Reading your notifications…'
}

export function NoticeBell({ username }: { username: string }) {
  const me = useMe()
  const notices = useNotices(me.data?.unread_notifications ?? 0)
  const read = useMarkRead()
  const readAll = useMarkAllRead()
  const navigate = useNavigate()
  const client = useQueryClient()
  const shown = notices.data?.items ?? []
  const unread = notices.data?.unread_count ?? 0
  const tasks = tasksOf(me.data, Date.now())
  const waitingCount = tasks.length + unread

  function open(notice: Notice) {
    if (notice.read_ts === null) {
      read.mutate(notice.id)
    }
    const link = noticeLink(notice, username)
    if (link) {
      void navigate({ to: link.to, params: { id: link.id } })
    }
  }

  function start({ to, row }: Task) {
    if (row) {
      void client.invalidateQueries({ queryKey: stockSplitsKey })
      void client.invalidateQueries({ queryKey: lotRisesKey })
    }
    void navigate({ to, hash: row, state: { asked: Date.now() } })
  }

  function readAgain() {
    void notices.refetch()
    if (me.data?.user.role === 'admin') {
      void me.refetch()
    }
  }

  const toDo: MenuItem[] = tasks.map((task) => ({
    key: task.key,
    label: task.text,
    detail: `Opens ${adminPageAt(task.to).name}`,
    onSelect: () => start(task),
  }))
  const waiting = emptyLine(notices.isFetched, notices.error)
  const entries: MenuItem[] =
    shown.length === 0
      ? [{ key: 'none', label: waiting, onSelect: () => undefined, disabled: true }]
      : shown.map((notice) => ({
          key: notice.id,
          label: noticeText(notice, username),
          detail: `${istDateTime(notice.created_ts)}${notice.read_ts === null ? ', unread' : ''}`,
          onSelect: () => open(notice),
        }))
  const markAll: MenuItem = {
    key: 'all',
    label: 'Mark all read',
    onSelect: () => readAll.mutate(undefined),
    disabled: unread === 0,
  }
  return (
    <span className={styles.bellSlot}>
      <Menu
        label={bellLabel(tasks.length, unread)}
        listLabel="Notifications"
        wide
        onOpen={readAgain}
        button={
          <>
            <BellIcon />
            {waitingCount > 0 && (
              <span className={styles.badge} aria-hidden="true">
                {countText(waitingCount)}
              </span>
            )}
          </>
        }
        items={[...toDo, ...entries, markAll]}
      />
    </span>
  )
}
