import { afterEach, describe, expect, it } from 'vitest'
import { overlayRoot } from '../../src/components/overlayRoot'

function inFullScreen(element: Element | null) {
  Object.defineProperty(document, 'fullscreenElement', { configurable: true, value: element })
}

describe('where a dialog or a drawer opens', () => {
  afterEach(() => inFullScreen(null))

  it('is the page, or what is in full screen, where it can be seen', () => {
    inFullScreen(null)
    expect(overlayRoot()).toBe(document.body)
    const shown = document.createElement('div')
    inFullScreen(shown)
    expect(overlayRoot()).toBe(shown)
  })
})
