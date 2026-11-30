import styles from '../../styles/docs.module.css'
import type { RenderedManual } from './renderManual'

const SECTION_DEPTH = 2

export function DocsContents({ manuals }: { manuals: readonly RenderedManual[] }) {
  return (
    <nav aria-label="Contents" className={styles.contents}>
      <ol>
        {manuals.map((manual) => (
          <li key={manual.id}>
            <a href={`#${manual.id}`}>{manual.title}</a>
            <ol>
              {manual.headings
                .filter((heading) => heading.depth === SECTION_DEPTH)
                .map((heading) => (
                  <li key={heading.id}>
                    <a href={`#${heading.id}`}>{heading.text}</a>
                  </li>
                ))}
            </ol>
          </li>
        ))}
      </ol>
    </nav>
  )
}
