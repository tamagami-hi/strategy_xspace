import { type RefObject, useLayoutEffect } from 'react'
import { rootFontPixels } from '../charts/figures'

export const LEAST_ROOM_REM = 15
export const SETTLE_MS = 100
const LAYOUT_ROUNDING = 1
const LAID_OVER = new Set(['fixed', 'absolute'])

function pixels(value: string) {
  return Number.parseFloat(value) || 0
}

function ancestorsOf(element: HTMLElement): HTMLElement[] {
  const parent = element.parentElement
  return parent && parent !== document.documentElement ? [parent, ...ancestorsOf(parent)] : []
}

function followingOf(element: Element): Element[] {
  const next = element.nextElementSibling
  return next ? [next, ...followingOf(next)] : []
}

function isInFlow(element: Element) {
  const style = getComputedStyle(element)
  const hidden = element instanceof HTMLElement && element.hidden
  return !hidden && element.getAttribute('aria-hidden') !== 'true' && style.display !== 'none' && !LAID_OVER.has(style.position)
}

function heldBelow(element: HTMLElement) {
  const bottom = element.getBoundingClientRect().bottom
  return followingOf(element)
    .filter(isInFlow)
    .map((sibling) => ({ box: sibling.getBoundingClientRect(), margin: pixels(getComputedStyle(sibling).marginBottom) }))
    .filter(({ box }) => box.top + LAYOUT_ROUNDING >= bottom)
    .reduce((end, { box, margin }) => Math.max(end, box.bottom + margin - bottom), pixels(getComputedStyle(element).marginBottom))
}

function endBelow(element: HTMLElement) {
  const holders = ancestorsOf(element)
  const padding = holders
    .map((each) => getComputedStyle(each))
    .reduce((end, style) => end + pixels(style.paddingBottom) + pixels(style.borderBottomWidth), 0)
  return [element, ...holders].reduce((end, each) => end + heldBelow(each), padding)
}

export function roomBelow(element: HTMLElement): string {
  const top = element.getBoundingClientRect().top + window.scrollY
  const room = Math.floor(window.innerHeight - top - endBelow(element))
  return `${Math.max(room / rootFontPixels(), LEAST_ROOM_REM)}rem`
}

export function useRoomBelow(target: RefObject<HTMLElement | null>, on: boolean) {
  useLayoutEffect(() => {
    const element = target.current
    if (!on || !element) {
      return undefined
    }
    const fit = () => {
      const room = roomBelow(element)
      if (element.style.maxHeight !== room) {
        element.style.maxHeight = room
      }
    }
    let frame = 0
    let settling: number | undefined
    const fitNextFrame = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(fit)
    }
    const fitAsItSettles = () => {
      if (settling === undefined) {
        fitNextFrame()
      }
      window.clearTimeout(settling)
      settling = window.setTimeout(() => {
        settling = undefined
        fit()
      }, SETTLE_MS)
    }
    fit()
    const watching = typeof ResizeObserver === 'function' ? new ResizeObserver(fitAsItSettles) : null
    for (const each of [...ancestorsOf(element), document.documentElement]) {
      watching?.observe(each)
    }
    window.addEventListener('resize', fitNextFrame)
    return () => {
      cancelAnimationFrame(frame)
      window.clearTimeout(settling)
      watching?.disconnect()
      window.removeEventListener('resize', fitNextFrame)
      element.style.maxHeight = ''
    }
  }, [target, on])
}
