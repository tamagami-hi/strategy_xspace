import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const PAGES = [join(process.cwd(), 'src'), join(process.cwd(), '..', 'docs', 'manual')]
const TEXT = /\.(tsx?|md)$/

function naming(word: RegExp) {
  return PAGES.flatMap((folder) =>
    readdirSync(folder, { recursive: true, encoding: 'utf8' }).filter((name) => TEXT.test(name) && word.test(readFileSync(join(folder, name), 'utf8'))),
  )
}

describe('the words of what time takes', () => {
  it('never call it income, on any page or in the manual', () => {
    expect(naming(/what time alone takes/i)).not.toEqual([])
    expect(naming(/\bincome\b/i)).toEqual([])
  })
})
