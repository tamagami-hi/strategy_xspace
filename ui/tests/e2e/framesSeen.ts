import type { Page } from '@playwright/test'

export interface Frame {
  onPage: boolean
  shown: boolean
  tableHeight: number
  pageHeight: number
  windowHeight: number
}

declare global {
  interface Window {
    __framesSeen?: Frame[]
  }
}

export async function watchTheFrames(page: Page, label: string) {
  await page.evaluate((name) => {
    const frames: Frame[] = []
    window.__framesSeen = frames
    const seen = () => {
      if (window.__framesSeen !== frames) {
        return
      }
      const table = document.querySelector(`table[aria-label="${name}"]`)
      frames.push({
        onPage: document.querySelector(`section[aria-label="${name}"]`) !== null,
        shown: table !== null,
        tableHeight: Math.round(table?.parentElement?.getBoundingClientRect().height ?? 0),
        pageHeight: (document.scrollingElement as HTMLElement).scrollHeight,
        windowHeight: window.innerHeight,
      })
      requestAnimationFrame(seen)
    }
    requestAnimationFrame(seen)
  }, label)
}

export async function framesSeen(page: Page): Promise<Frame[]> {
  return page.evaluate(() => {
    const frames = window.__framesSeen ?? []
    window.__framesSeen = undefined
    return frames
  })
}

export function heightsOnceShown(frames: readonly Frame[]) {
  return [...new Set(frames.filter((frame) => frame.shown).map((frame) => frame.tableHeight))]
}

export function mostOverflow(frames: readonly Frame[]) {
  return Math.max(0, ...frames.filter((frame) => frame.onPage).map((frame) => frame.pageHeight - frame.windowHeight))
}
