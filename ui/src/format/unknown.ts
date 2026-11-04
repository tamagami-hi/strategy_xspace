export const UNKNOWN = 'unknown'

export function known<T>(value: T | null, text: (value: T) => string) {
  return value === null ? UNKNOWN : text(value)
}
