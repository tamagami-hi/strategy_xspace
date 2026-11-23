type Triple = [number, number, number]
export type Vision = 'protan' | 'deutan'

const MACHADO: Record<Vision, Triple[]> = {
  protan: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deutan: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
}

function channels(hex: string): Triple {
  const plain = hex.trim().replace(/^#/, '')
  if (!/^[0-9a-f]{6}$/i.test(plain)) {
    throw new Error(`not a #rrggbb colour: ${hex}`)
  }
  return [0, 2, 4].map((at) => Number.parseInt(plain.slice(at, at + 2), 16) / 255) as Triple
}

function linear(hex: string): Triple {
  return channels(hex).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)) as Triple
}

function labOf([r, g, b]: Triple): Triple {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ]
}

function simulated(hex: string, vision: Vision): Triple {
  const rgb = linear(hex)
  return MACHADO[vision].map((row) =>
    Math.min(1, Math.max(0, row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2])),
  ) as Triple
}

export function oklch(hex: string) {
  const [l, a, b] = labOf(linear(hex))
  return { l, c: Math.hypot(a, b), h: ((Math.atan2(b, a) * 180) / Math.PI + 360) % 360 }
}

export function deltaE(first: string, second: string, vision?: Vision) {
  const one = labOf(vision ? simulated(first, vision) : linear(first))
  const two = labOf(vision ? simulated(second, vision) : linear(second))
  return 100 * Math.hypot(one[0] - two[0], one[1] - two[1], one[2] - two[2])
}

function luminance(hex: string) {
  const [r, g, b] = linear(hex)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

export function contrast(first: string, second: string) {
  const [high, low] = [luminance(first), luminance(second)].sort((a, b) => b - a)
  return (high + 0.05) / (low + 0.05)
}

export function hueSpread(colours: readonly string[]) {
  const hues = colours.map((colour) => oklch(colour).h)
  const spread = Math.max(...hues) - Math.min(...hues)
  return spread > 180 ? 360 - spread : spread
}
