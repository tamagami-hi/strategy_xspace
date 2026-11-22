export function adminNote(owner: string | undefined, what: 'run' | 'strategy') {
  return `Opened as the admin, read-only: this is ${owner ? `${owner}'s` : "another user's"} ${what}`
}
