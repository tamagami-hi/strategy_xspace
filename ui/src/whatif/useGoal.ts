import { type RefObject, useEffect, useRef } from 'react'

export type Does = 'up' | 'down' | 'remove' | 'swap'

export interface Goal {
  place: string | null
  does?: Does
}

function find(root: HTMLElement | null, { place, does }: Goal) {
  if (place === null) {
    return root?.querySelector<HTMLElement>('[data-does="add"]')
  }
  const card = root?.querySelector<HTMLElement>(`[data-place="${place}"]`)
  return does === undefined ? card : (card?.querySelector<HTMLElement>(`[data-does="${does}"]`) ?? card)
}

export function useGoal(root: RefObject<HTMLElement | null>, charts: readonly { id: string }[]) {
  const goal = useRef<Goal | null>(null)
  useEffect(() => {
    if (goal.current === null) {
      return
    }
    const target = find(root.current, goal.current)
    goal.current = null
    target?.focus()
    if (target && document.activeElement !== target) {
      target.closest<HTMLElement>('[data-place]')?.focus()
    }
  }, [charts, root])
  return (next: Goal) => {
    goal.current = next
  }
}
