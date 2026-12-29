import { afterEach, describe, expect, it, vi } from 'vitest'
import { allText, copiedText, copyText } from '../../../src/pages/docs/clipboard'
import { MANUALS } from '../../../src/pages/docs/manuals'

const HIDDEN = 'hidden-source'
const MANUALS_SHOWN = [
  { file: 'a.md', title: 'The first', source: '\n# The first\n\nOne.\n\n' },
  { file: 'b.md', title: 'Second, and last', source: '# Second, and last\n\nTwo.\n' },
]

function clipboard(writeText: (text: string) => Promise<void>) {
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
}

function noClipboard() {
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined })
}

function selectionCopies(answer: boolean | Error) {
  const seen: { value: string; readOnly: boolean; className: string; selected: string }[] = []
  const command = vi.fn((name: string) => {
    const area = document.activeElement as HTMLTextAreaElement
    seen.push({
      value: area.value,
      readOnly: area.readOnly,
      className: area.className,
      selected: area.value.slice(area.selectionStart, area.selectionEnd),
    })
    expect(name).toBe('copy')
    if (answer instanceof Error) {
      throw answer
    }
    return answer
  })
  Object.defineProperty(document, 'execCommand', { configurable: true, value: command })
  return { command, seen }
}

afterEach(() => {
  noClipboard()
  Reflect.deleteProperty(document, 'execCommand')
  document.body.replaceChildren()
})

describe('the text Copy all copies', () => {
  it('is a preface counting and naming the manuals, then each one whole, trimmed, between lines holding ---', () => {
    expect(allText(MANUALS_SHOWN)).toBe(
      'StrategySpace docs, two manuals in full: The first (a.md); Second, and last (b.md).\n\n' +
        '# The first\n\nOne.\n\n---\n\n# Second, and last\n\nTwo.\n',
    )
  })

  it('holds every word of the seven manuals as served', () => {
    const text = allText(MANUALS.map((manual) => ({ ...manual, title: manual.id })))
    expect(text.split('\n')[0]).toBe(
      'StrategySpace docs, seven manuals in full: getting-started (getting-started.md); strategies (strategies.md); expressions (expressions.md); sweeps (sweeps.md); simulator (simulator.md); what-if (what-if.md); claude (claude.md).',
    )
    for (const manual of MANUALS) {
      expect(text).toContain(`\n\n${manual.source.trim()}\n`)
    }
  })

  it('is said with the manuals and its characters counted as the app counts', () => {
    expect(copiedText('a₹\n'.repeat(4000), 4)).toBe('Copied all four manuals, 12,000 characters')
    expect(copiedText('a', 12)).toBe('Copied all 12 manuals, 1 character')
  })
})

describe('copyText', () => {
  it('writes to the clipboard when the browser offers it, and selects nothing', async () => {
    const writeText = vi.fn(async () => undefined)
    clipboard(writeText)
    const { command } = selectionCopies(true)
    expect(await copyText('the manuals', HIDDEN)).toBe(true)
    expect(writeText).toHaveBeenCalledWith('the manuals')
    expect(command).not.toHaveBeenCalled()
  })

  it('copies from a hidden read-only box when the clipboard is missing, then puts the focus back', async () => {
    noClipboard()
    const button = document.createElement('button')
    document.body.append(button)
    button.focus()
    const { seen } = selectionCopies(true)
    expect(await copyText('the manuals', HIDDEN)).toBe(true)
    expect(seen).toEqual([{ value: 'the manuals', readOnly: true, className: HIDDEN, selected: 'the manuals' }])
    expect(document.querySelector('textarea')).toBeNull()
    expect(document.activeElement).toBe(button)
  })

  it('copies from the hidden box when the browser refuses the clipboard', async () => {
    clipboard(async () => {
      throw new DOMException('not allowed', 'NotAllowedError')
    })
    const { command } = selectionCopies(true)
    expect(await copyText('the manuals', HIDDEN)).toBe(true)
    expect(command).toHaveBeenCalledOnce()
  })

  it.each([
    ['answers no', false],
    ['throws', new Error('no such command')],
  ])('says it failed when the copy command %s too', async (_, answer) => {
    noClipboard()
    selectionCopies(answer)
    expect(await copyText('the manuals', HIDDEN)).toBe(false)
    expect(document.querySelector('textarea')).toBeNull()
  })
})
