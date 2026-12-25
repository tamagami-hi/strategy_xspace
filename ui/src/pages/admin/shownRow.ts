import { useEffect } from 'react'

export function splitRow(id: number) {
  return `split-${id}`
}

export function risesRow(day: string) {
  return `rises-${day}`
}

export function useShownRow(shown: string, isRead: boolean) {
  useEffect(() => {
    if (isRead && shown !== '') {
      document.getElementById(shown)?.querySelector('button')?.focus()
    }
  }, [shown, isRead])
}

export function rowMark(id: string, shown: string) {
  return { id, 'aria-current': id === shown || undefined }
}
