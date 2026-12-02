import type { Notice } from '../../api/types/sharing'

export type NoticeLink = { to: '/runs/$id' | '/strategies/$id'; id: string } | null

export function noticeText(notice: Notice, me: string): string {
  const actor = notice.actor.username
  const { name } = notice.subject
  const owner = notice.owner.username
  if (notice.kind === 'run_shared') {
    return `${actor} shared the run ${name} with you`
  }
  if (notice.kind === 'strategy_copied') {
    return `${actor} gave you a copy of ${name}`
  }
  if (notice.kind === 'share_stopped') {
    if (owner === me) {
      return `${actor} stopped sharing your run ${name} with ${notice.receiver.username}`
    }
    return owner === actor
      ? `${actor} stopped sharing the run ${name} with you`
      : `${actor} stopped sharing ${owner}'s run ${name} with you`
  }
  return `${actor}: ${name}`
}

export function noticeLink(notice: Notice, me: string): NoticeLink {
  const { id } = notice.subject
  if (notice.kind === 'run_shared' || (notice.kind === 'share_stopped' && notice.owner.username === me)) {
    return { to: '/runs/$id', id }
  }
  if (notice.kind === 'strategy_copied') {
    return { to: '/strategies/$id', id }
  }
  return null
}
