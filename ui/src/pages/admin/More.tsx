import type { UseInfiniteQueryResult } from '@tanstack/react-query'
import { type Pages, rowsOf } from '../../api/queries/admin'
import styles from '../../styles/admin.module.css'

const UNCOUNTED = 'more than 10,000'

export function More<Row>({ pages, noun }: { pages: UseInfiniteQueryResult<Pages<Row>>; noun: string }) {
  const newest = pages.data?.pages.at(-1)
  if (!newest) {
    return null
  }
  return (
    <div className={styles.tools}>
      <p className={styles.note}>
        {rowsOf(pages.data).length} of {newest.total ?? UNCOUNTED} {noun}
      </p>
      {pages.hasNextPage && (
        <button type="button" disabled={pages.isFetchingNextPage} onClick={() => void pages.fetchNextPage()}>
          Show more
        </button>
      )}
    </div>
  )
}
