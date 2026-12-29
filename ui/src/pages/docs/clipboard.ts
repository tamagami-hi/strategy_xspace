import { countText, counted, unitOf } from '../../format/counts'

export interface CopiedManual {
  file: string
  title: string
  source: string
}

const BETWEEN_MANUALS = '\n\n---\n\n'
const NUMBER_WORDS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten']

export const REFUSED = 'The browser refused to copy. Select the text and press Ctrl C (⌘ C) instead.'

export function manualsText(count: number): string {
  return `${NUMBER_WORDS[count] ?? countText(count)} ${unitOf(count, 'manuals')}`
}

export function allText(manuals: readonly CopiedManual[]): string {
  const named = manuals.map((manual) => `${manual.title} (${manual.file})`).join('; ')
  const preface = `StrategySpace docs, ${manualsText(manuals.length)} in full: ${named}.`
  return `${preface}\n\n${manuals.map((manual) => manual.source.trim()).join(BETWEEN_MANUALS)}\n`
}

export function copiedText(text: string, manuals: number): string {
  return `Copied all ${manualsText(manuals)}, ${counted([...text].length, 'characters')}`
}

async function throughTheClipboard(text: string) {
  if (!navigator.clipboard?.writeText) {
    return false
  }
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

function throughASelection(text: string, hiddenClass: string) {
  const focused = document.activeElement
  const source = document.createElement('textarea')
  source.value = text
  source.readOnly = true
  source.className = hiddenClass
  source.setAttribute('aria-hidden', 'true')
  source.tabIndex = -1
  document.body.append(source)
  source.focus()
  source.select()
  try {
    return document.execCommand('copy')
  } catch {
    return false
  } finally {
    source.remove()
    if (focused instanceof HTMLElement) {
      focused.focus()
    }
  }
}

export async function copyText(text: string, hiddenClass: string): Promise<boolean> {
  return (await throughTheClipboard(text)) || throughASelection(text, hiddenClass)
}
