export function adminNote(owner: string, what: 'run' | 'strategy') {
  return `Opened as the admin, read-only: this is ${owner}'s ${what}`
}
