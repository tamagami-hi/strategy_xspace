import { useNavigate } from '@tanstack/react-router'
import { useMe } from '../../api/queries/admin'
import { useMarkAllRead, useMarkRead, useNotices } from '../../api/queries/sharing'
import type { Notice } from '../../api/types/sharing'
import { Menu, type MenuItem } from '../../components/Menu'
import { BellIcon } from '../../components/icons'
import { istDateTime } from '../../format/time'
import styles from '../../styles/shell.module.css'
import { noticeLink, noticeText } from './noticeText'

const MOST_SHOWN = 99

function countText(unread: number) {
  return unread > MOST_SHOWN ? `${MOST_SHOWN}+` : String(unread)
}

function emptyLine(fetched: boolean, error: Error | null) {
  if (error) {
    return `The notifications cannot be read: ${error.message}`
  }
  return fetched ? 'Nothing is shared with you yet' : 'Reading your notifications…'
}

export function NoticeBell({ username }: { username: string }) {
  const notices = useNotices(useMe().data?.unread_notifications ?? 0)
  const read = useMarkRead()
  const readAll = useMarkAllRead()
  const navigate = useNavigate()
  const shown = notices.data?.items ?? []
  const unread = notices.data?.unread_count ?? 0

  function open(notice: Notice) {
    if (notice.read_ts === null) {
      read.mutate(notice.id)
    }
    const link = noticeLink(notice, username)
    if (link) {
      void navigate({ to: link.to, params: { id: link.id } })
    }
  }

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
        label={unread > 0 ? `Notifications: ${unread} unread` : 'Notifications'}
        listLabel="Notifications"
        wide
        onOpen={() => void notices.refetch()}
        button={
          <>
            <BellIcon />
            {unread > 0 && (
              <span className={styles.badge} aria-hidden="true">
                {countText(unread)}
              </span>
            )}
          </>
        }
        items={[...entries, markAll]}
      />
    </span>
  )
}
