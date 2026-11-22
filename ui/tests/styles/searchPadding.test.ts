import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'

const STYLES = join(process.cwd(), 'src', 'styles')

function load(...names: string[]) {
  for (const name of names) {
    const style = document.createElement('style')
    style.textContent = readFileSync(join(STYLES, name), 'utf8')
    document.head.append(style)
  }
}

function searchPadding() {
  const label = document.createElement('label')
  label.className = 'search'
  label.innerHTML = '<svg class="icon"></svg><input type="search" placeholder="Search">'
  document.body.append(label)
  return getComputedStyle(label.querySelector('input') as HTMLInputElement).paddingLeft
}

afterEach(() => {
  document.head.innerHTML = ''
  document.body.innerHTML = ''
})

describe("ListView's search box", () => {
  it("keeps the room its icon needs when base.css loads after it, as main.tsx's imports put it", () => {
    load('components.module.css')
    const room = searchPadding()
    document.body.innerHTML = ''
    load('base.css')
    expect(room).not.toBe('0')
    expect(searchPadding()).toBe(room)
  })
})
