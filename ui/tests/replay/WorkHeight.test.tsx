import { act, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { resetCharts } from './lightweightCharts'
import { watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

function placedAt(top: number) {
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(() => DOMRect.fromRect({ x: 0, y: top, width: 100, height: 100 }))
}

const FOLDED = 112
const UNFOLDED = 400

function placedBelowThePicker() {
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(() => {
    const picker = document.querySelector<HTMLFormElement>('form[aria-label="Open a day"]')
    const top = picker !== null && !picker.hidden ? UNFOLDED : FOLDED
    return DOMRect.fromRect({ x: 0, y: top, width: 100, height: 100 })
  })
}

function viewer() {
  const strip = screen.getByRole('group', { name: 'The day watched' })
  if (strip.parentElement === null) {
    throw new Error('the strip has no viewer')
  }
  return strip.parentElement
}

describe('the charts of a watched day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })
  afterEach(() => vi.restoreAllMocks())

  it('start where the work begins and take the window below it, measured again as the page moves', async () => {
    placedAt(112)
    await watch()
    expect(viewer().style.getPropertyValue('--work-top')).toBe('7rem')
    placedAt(160)
    act(() => {
      window.dispatchEvent(new Event('resize'))
    })
    expect(viewer().style.getPropertyValue('--work-top')).toBe('10rem')
  })

  it('measures where the work begins with the picker already folded as the day opens', async () => {
    placedBelowThePicker()
    await watch()
    expect(viewer().style.getPropertyValue('--work-top')).toBe('7rem')
  })
})
