const SPACES = /\s+/g
const ITEM_JOIN = '; '

function clean(text: string | null) {
  return (text ?? '').replace(SPACES, ' ').trim()
}

export function cellWords(cell: HTMLElement): string {
  const items = [...cell.querySelectorAll('li')]
  if (items.length > 0) {
    return items.map((item) => clean(item.textContent)).join(ITEM_JOIN)
  }
  const basis = cell.querySelector('[data-basis]')
  if (basis === null) {
    return clean(cell.textContent)
  }
  const figure = [...cell.childNodes]
    .filter((node) => !node.contains(basis))
    .map((node) => node.textContent)
    .join('')
  return `${clean(figure)} (${clean(basis.textContent)})`
}
