import { readFileSync, readdirSync, statSync } from 'node:fs'
import { basename, dirname, join, relative, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SOURCE = join(process.cwd(), 'src')
const STYLES = join(SOURCE, 'styles')
const MODULE = /\.module\.css$/
const CODE = /\.(ts|tsx)$/
const IMPORT = /import\s+(\w+)\s+from\s+['"]([^'"]+\.module\.css)['"]/g
const CLASS = /\.(-?[A-Za-z_][\w-]*)/g

function files(folder: string, pattern: RegExp): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name)
    return statSync(path).isDirectory() ? files(path, pattern) : pattern.test(name) ? [path] : []
  })
}

function classesOf(css: string): string[] {
  const preludes = css
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split(/(?<=[{};])/)
    .filter((part) => part.endsWith('{'))
    .map((part) => part.slice(0, -1).trim())
    .filter((prelude) => !prelude.startsWith('@'))
  const found = preludes.flatMap((prelude) => [...prelude.matchAll(CLASS)].map((match) => match[1]))
  return [...new Set(found)].sort()
}

function readsOf(code: string, from: string): Map<string, Set<string>> {
  const reads = new Map<string, Set<string>>()
  const body = code.replace(IMPORT, '')
  for (const [, binding, path] of code.matchAll(IMPORT)) {
    const sheet = resolve(dirname(from), path)
    const names = reads.get(sheet) ?? new Set<string>()
    const access = new RegExp(`\\b${binding}(?:\\.([A-Za-z_][\\w]*)|\\[['"]([\\w-]+)['"]\\])`, 'g')
    for (const match of body.matchAll(access)) names.add(match[1] ?? match[2])
    reads.set(sheet, names)
  }
  return reads
}

function everyRead(): Map<string, Set<string>> {
  const all = new Map<string, Set<string>>()
  for (const path of files(SOURCE, CODE)) {
    for (const [sheet, names] of readsOf(readFileSync(path, 'utf8'), path)) {
      all.set(sheet, new Set([...(all.get(sheet) ?? []), ...names]))
    }
  }
  return all
}

describe('every CSS module class in ui/src/styles has a reader in ui/src', () => {
  it('finds the classes of selectors, not of values, at-rules or comments', () => {
    const css = '/* .gone */\n.a, .b > .c:hover { margin: 0.5rem; }\n@media (min-width: 48rem) { .d .a { width: 1.5em; } }\n.e { &.f { gap: 1rem } }'
    expect(classesOf(css)).toEqual(['a', 'b', 'c', 'd', 'e', 'f'])
  })

  it('counts a class as read only through the binding of its own sheet, never by its import line', () => {
    const from = join(SOURCE, 'pages', 'x', 'Page.tsx')
    const code = "import a from '../../styles/a.module.css'\nimport other from '../../styles/b.module.css'\n<div className={a.one} /><p className={other['two']} />"
    const reads = readsOf(code, from)
    expect([...(reads.get(join(STYLES, 'a.module.css')) ?? [])]).toEqual(['one'])
    expect([...(reads.get(join(STYLES, 'b.module.css')) ?? [])]).toEqual(['two'])
  })

  it('leaves no class without a reader', () => {
    const reads = everyRead()
    const unread = files(STYLES, MODULE).flatMap((sheet) =>
      classesOf(readFileSync(sheet, 'utf8'))
        .filter((name) => !reads.get(sheet)?.has(name))
        .map((name) => `${basename(sheet)}: .${name}`),
    )
    expect(unread, `no file in ${relative(process.cwd(), SOURCE)} reads these`).toEqual([])
  })

  it('reads no class its sheet does not have', () => {
    const missing = [...everyRead()].flatMap(([sheet, names]) => {
      const classes = new Set(classesOf(readFileSync(sheet, 'utf8')))
      return [...names].filter((name) => !classes.has(name)).map((name) => `${basename(sheet)}: .${name}`)
    })
    expect(missing, 'these are read but undefined, so the element takes no class').toEqual([])
  })
})
