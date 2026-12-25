import type { Locator, Page } from '@playwright/test'

const NEAR = 30
const OPAQUE = 200

function colour(page: Page, name: string) {
  return page.evaluate((variable) => {
    const probe = document.createElement('span')
    probe.style.color = `var(${variable})`
    document.body.append(probe)
    const found = getComputedStyle(probe).color
    probe.remove()
    return found
  }, name)
}

export async function pixelsIn(page: Page, chart: Locator, variable: string) {
  const wanted = await colour(page, variable)
  return chart.evaluate(
    (node, { rgb, near, opaque }) => {
      const target = (rgb.match(/\d+/g) ?? []).slice(0, 3).map(Number)
      const box = node.getBoundingClientRect()
      let count = 0
      for (const canvas of node.querySelectorAll('canvas')) {
        const shown = canvas.getBoundingClientRect()
        if (shown.width < box.width / 2 || shown.height < box.height / 2) {
          continue
        }
        const pixels = canvas.getContext('2d')?.getImageData(0, 0, canvas.width, canvas.height).data ?? new Uint8ClampedArray()
        for (let at = 0; at < pixels.length; at += 4) {
          const close = target.reduce((sum, value, channel) => sum + Math.abs(pixels[at + channel] - value), 0) < near
          if (close && pixels[at + 3] > opaque) {
            count += 1
          }
        }
      }
      return count
    },
    { rgb: wanted, near: NEAR, opaque: OPAQUE },
  )
}
