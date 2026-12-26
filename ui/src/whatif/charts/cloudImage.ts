import { tinted } from '../../replay/charts/positionBoxes'
import type { Counts } from './picture'

const CHANNELS = 4
const OPAQUE = 255
const STRONGEST = 0.7
const EVEN_SPREADS = 2

export interface CloudPixels {
  width: number
  height: number
  data: Uint8ClampedArray<ArrayBuffer>
}

function channelsOf(colour: string): number[] {
  return (tinted(colour, 1).match(/\d+/g) ?? []).slice(0, CHANNELS - 1).map(Number)
}

export function cloudPixels({ counts, paths }: Pick<Counts, 'counts' | 'paths'>, colour: string): CloudPixels {
  const width = counts.length
  const height = counts.at(0)?.length ?? 0
  const data = new Uint8ClampedArray(width * height * CHANNELS)
  const evenly = (EVEN_SPREADS * paths) / Math.max(1, height)
  const [red, green, blue] = channelsOf(colour)
  counts.forEach((row, column) => {
    row.forEach((count, step) => {
      if (count > 0) {
        const pixel = ((height - 1 - step) * width + column) * CHANNELS
        data[pixel] = red
        data[pixel + 1] = green
        data[pixel + 2] = blue
        data[pixel + 3] = OPAQUE * STRONGEST * (1 - Math.exp(-count / evenly))
      }
    })
  })
  return { width, height, data }
}

export function cloudImage({ width, height, data }: CloudPixels): HTMLCanvasElement | null {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const context = width * height === 0 ? null : canvas.getContext('2d')
  if (context === null) {
    return null
  }
  context.putImageData(new ImageData(data, width, height), 0, 0)
  return canvas
}
