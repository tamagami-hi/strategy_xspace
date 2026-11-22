import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { describe, expect, it } from 'vitest'

const SOURCE = join(process.cwd(), 'src')
const TEXT = /\.(ts|tsx|css|html|svg)$/
const PIXELS = /(?:\d|\}|['"`])px\b/

function files(folder: string): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name)
    return statSync(path).isDirectory() ? files(path) : TEXT.test(name) ? [path] : []
  })
}

function pixelLines(text: string) {
  return text
    .split('\n')
    .map((line, index) => [index + 1, line] as const)
    .filter(([, line]) => PIXELS.test(line))
}

describe('UI-1: no fixed pixels in ui/src', () => {
  it('finds a pixel size however it is written', () => {
    expect(pixelLines('a { border: 1px solid; }\nb { top: 0.5rem; }')).toEqual([[1, 'a { border: 1px solid; }']])
    expect(pixelLines('width: `${size}px`')).toHaveLength(1)
    expect(pixelLines("height: '12.5px'")).toHaveLength(1)
    expect(pixelLines("unit = 'px'")).toHaveLength(1)
    expect(pixelLines('pixel ratio, expires, 0.0625rem, thin')).toHaveLength(0)
  })

  it('has none in any source file', () => {
    const found = files(SOURCE).flatMap((path) =>
      pixelLines(readFileSync(path, 'utf8')).map(([line, text]) => `${relative(SOURCE, path)}:${line}: ${text.trim()}`),
    )
    expect(found).toEqual([])
  })
})
