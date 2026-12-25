import tabs from '../../styles/runTabs.module.css'

const LONG = 300
const START = 240
const CLAUSE_ENDS = ['; ', '. ', ': ']

export function beginningOf(text: string) {
  const start = text.slice(0, START)
  const clause = Math.max(...CLAUSE_ENDS.map((end) => start.lastIndexOf(end)))
  return clause > START / 2 ? start.slice(0, clause + 1) : start.slice(0, start.lastIndexOf(' '))
}

export function LongWords({ text }: { text: string }) {
  if (text.length <= LONG) {
    return text
  }
  const beginning = beginningOf(text)
  return (
    <details className={tabs.long}>
      <summary>
        {beginning} <span>Show all</span>
      </summary>
      <p>{text.slice(beginning.length).trim()}</p>
    </details>
  )
}
