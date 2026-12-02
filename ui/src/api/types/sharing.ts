export interface DirectoryUser {
  id: string
  username: string
}

export interface Notice {
  id: string
  kind: string
  actor: { id: string; username: string }
  owner: { username: string }
  receiver: { username: string }
  subject: { kind: string; id: string; name: string }
  created_ts: number
  read_ts: number | null
}

export interface Notices {
  items: Notice[]
  next_cursor: string | null
  total: number | null
  unread_count: number
}

export interface Given {
  kind: 'run' | 'copy'
  subject: { id: string; name: string }
  source: { id: string; name: string | null; version: number | null } | null
  owner: DirectoryUser
  receiver: DirectoryUser
  created_ts: number
}
