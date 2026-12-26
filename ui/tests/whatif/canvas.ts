import { vi } from 'vitest'

export interface Stroke {
  kind: 'stroke'
  colour: string
  wide: number
  dash: number[]
  alpha: number
  from: number
  path: (number[] | null)[]
}
export interface Blit {
  kind: 'image'
  from: number
  box: number[]
  image: { width: number; height: number; data: number[] }
}
export interface Word {
  kind: 'text'
  words: string
  colour: string
  at: number[]
  base: string
}
export type Painted = Stroke | Blit | Word

export const LETTER_WIDTH = 6
const ROUND = 100

function tidy(value: number) {
  return Math.round(value * ROUND) / ROUND
}

class FakeImageData {
  data: Uint8ClampedArray
  width: number
  height: number
  constructor(data: Uint8ClampedArray, width: number, height: number) {
    this.data = data
    this.width = width
    this.height = height
  }
}

export function stubCanvas() {
  const made: FakeImageData[] = []
  const put = new WeakMap<HTMLCanvasElement, FakeImageData>()
  vi.stubGlobal('ImageData', FakeImageData)
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function context(this: HTMLCanvasElement) {
    return {
      putImageData: (image: FakeImageData) => {
        made.push(image)
        put.set(this, image)
      },
    } as never
  })
  return { made, imageOf: (canvas: HTMLCanvasElement) => put.get(canvas) }
}

export function recorder(imageOf: (canvas: HTMLCanvasElement) => FakeImageData | undefined, size = { width: 400, height: 200 }) {
  const painted: Painted[] = []
  const haloed: string[][] = []
  let path: (number[] | null)[] = []
  let dash: number[] = []
  let rect = 0
  let from = 0
  const saved: number[] = []
  const context = {
    strokeStyle: '',
    fillStyle: '',
    globalAlpha: 1,
    lineWidth: 1,
    lineJoin: '',
    font: '',
    textBaseline: '',
    imageSmoothingEnabled: false,
    save: () => saved.push(from),
    restore: () => (from = saved.pop() ?? 0),
    beginPath: () => (path = []),
    rect: (left: number) => (rect = left),
    clip: () => (from = rect),
    moveTo(x: number, y: number) {
      path = path.length === 0 ? [[tidy(x), tidy(y)]] : [...path, null, [tidy(x), tidy(y)]]
    },
    lineTo: (x: number, y: number) => path.push([tidy(x), tidy(y)]),
    setLineDash: (next: number[]) => (dash = next.map(tidy)),
    measureText: (words: string) => ({ width: words.length * LETTER_WIDTH }),
    stroke() {
      painted.push({ kind: 'stroke', colour: this.strokeStyle, wide: this.lineWidth, dash, alpha: this.globalAlpha, from: tidy(from), path })
    },
    drawImage(canvas: HTMLCanvasElement, ...box: number[]) {
      const image = imageOf(canvas)
      painted.push({ kind: 'image', from: tidy(from), box: box.map(tidy), image: { width: image?.width ?? 0, height: image?.height ?? 0, data: [...(image?.data ?? [])] } })
    },
    strokeText(words: string) {
      haloed.push([words, this.strokeStyle])
    },
    fillText(words: string, x: number, y: number) {
      painted.push({ kind: 'text', words, colour: this.fillStyle, at: [tidy(x), tidy(y)], base: this.textBaseline })
    },
  }
  const target = { useMediaCoordinateSpace: (paint: (scope: object) => void) => paint({ context, mediaSize: size }) }
  return { painted, haloed, target }
}
