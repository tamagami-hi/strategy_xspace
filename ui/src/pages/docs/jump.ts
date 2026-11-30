import { scrollBehaviour } from '../../components/SectionIndex'

export function jumpTo(id: string, behavior: ScrollBehavior = scrollBehaviour()): boolean {
  const target = document.getElementById(id)
  if (!target) {
    return false
  }
  target.scrollIntoView?.({ behavior, block: 'start' })
  target.focus({ preventScroll: true })
  return true
}
