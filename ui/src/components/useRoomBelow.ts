import { type RefObject, useLayoutEffect } from 'react'
import { rootFontPixels } from '../charts/figures'

export const LEAST_WINDOW_SHARE = 0.5
export const SETTLE_MS = 100
const LAYOUT_ROUNDING = 1
const LAID_OVER = new Set(['fixed', 'absolute'])

export interface Room {
  least: string
  most: string
}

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

function precedingOf(element: Element): Element[] {
  const before = element.previousElementSibling
  return before ? [before, ...precedingOf(before)] : []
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

function overColumnsOf(element: HTMLElement) {
  const { left, right } = element.getBoundingClientRect()
  return (each: Element) => {
    const box = each.getBoundingClientRect()
    return box.left < right && box.right > left
  }
}

function stuckAbove(element: HTMLElement) {
  return ancestorsOf(element)
    .flatMap(precedingOf)
    .filter((each) => getComputedStyle(each).position === 'sticky')
    .filter(overColumnsOf(element))
    .reduce((most, each) => Math.max(most, each.getBoundingClientRect().height), 0)
}

function inRem(pixels: number) {
  return `${Math.floor(pixels) / rootFontPixels()}rem`
}

export function roomBelow(element: HTMLElement): Room {
  const shown = window.innerHeight
  const end = endBelow(element)
  const top = element.getBoundingClientRect().top + window.scrollY
  const firstWindow = shown - top - end
  const underTheBar = shown - stuckAbove(element) - end
  const least = shown * LEAST_WINDOW_SHARE
  const most = [firstWindow, underTheBar].find((room) => room >= least)
  return {
    least: firstWindow > 0 ? inRem(firstWindow) : '',
    most: most === undefined ? '' : inRem(most),
  }
}

export function useRoomBelow(target: RefObject<HTMLElement | null>, scrolls = true) {
  useLayoutEffect(() => {
    const element = target.current
    if (!element) {
      return undefined
    }
    const fit = () => {
      const { least, most } = roomBelow(element)
      if (element.style.minHeight !== least) {
        element.style.minHeight = least
      }
      if (scrolls && element.style.maxHeight !== most) {
        element.style.maxHeight = most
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
    const rebuilt = typeof MutationObserver === 'function' ? new MutationObserver(fit) : null
    for (const each of [element, ...ancestorsOf(element)]) {
      rebuilt?.observe(each, { childList: true })
    }
    window.addEventListener('resize', fitNextFrame)
    return () => {
      cancelAnimationFrame(frame)
      window.clearTimeout(settling)
      watching?.disconnect()
      rebuilt?.disconnect()
      window.removeEventListener('resize', fitNextFrame)
      element.style.minHeight = ''
      element.style.maxHeight = ''
    }
  }, [target, scrolls])
}
