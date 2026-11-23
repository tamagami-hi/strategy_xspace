import { render, screen } from '@testing-library/react'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { Sparkline } from '../../src/charts/Sparkline'

const HOME_CSS = readFileSync(join(process.cwd(), 'src/styles/home.module.css'), 'utf8')

function strokeOf(tone: 'gain' | 'loss') {
  const style = document.createElement('style')
  style.textContent = HOME_CSS
  document.head.append(style)
  document.body.innerHTML = `<svg class="spark" data-tone="${tone}"><polyline points="0,0 1,1"></polyline></svg>`
  return getComputedStyle(document.querySelector('polyline') as Element).getPropertyValue('stroke')
}

describe('Sparkline', () => {
  afterEach(() => {
    document.head.innerHTML = ''
    document.body.innerHTML = ''
  })

  it('keeps its box, out of the reading order, until it has two known values', () => {
    const { container, rerender } = render(<Sparkline label="Equity of run r1" values={[null, 5]} />)
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
    expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true')
    rerender(<Sparkline label="Equity of run r1" values={[1, 5]} />)
    expect(screen.getByRole('img', { name: 'Equity of run r1' })).toBeInTheDocument()
  })

  it('strokes a gain and a loss with the chart palette of UI-3, never the accent or the text tokens', () => {
    expect(strokeOf('gain')).toBe('var(--chart-gain)')
    expect(strokeOf('loss')).toBe('var(--chart-loss)')
  })
})
