const SPACING_MS = 120

let next = 0

export function paced<T>(read: () => Promise<T>): Promise<T> {
  const now = Date.now()
  const at = Math.max(now, next)
  next = at + SPACING_MS
  return new Promise((resolve) => setTimeout(resolve, at - now)).then(read)
}
