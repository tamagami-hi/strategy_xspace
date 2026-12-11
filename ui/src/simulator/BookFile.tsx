import { type ChangeEvent, useRef, useState } from 'react'
import { readBookExport, useImportBook } from '../api/queries/book'
import { Problems } from '../pages/admin/Problems'
import { replayStore } from '../replay/replayStore'
import type { ReplaySession } from '../replay/useReplaySession'
import components from '../styles/components.module.css'
import styles from '../styles/simulator.module.css'

function download(name: string, content: unknown) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(content, null, 2)], { type: 'application/json' }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  URL.revokeObjectURL(url)
}

async function parsed(file: File): Promise<unknown> {
  const text = await file.text()
  try {
    return JSON.parse(text) as unknown
  } catch {
    throw new Error(`${file.name} is not a book exported here: it is not JSON`)
  }
}

export function BookFile({ session }: { session: ReplaySession }) {
  const { id, underlying, date } = session
  const importing = useImportBook()
  const [problem, setProblem] = useState<Error | null>(null)
  const chooser = useRef<HTMLInputElement>(null)
  const exported = () => {
    setProblem(null)
    readBookExport(id).then((file) => download(`book-${underlying}-${date}.json`, file), setProblem)
  }
  const chosen = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0]
    event.target.value = ''
    if (file === undefined) {
      return
    }
    setProblem(null)
    try {
      const book = await importing.mutateAsync({ id, book: await parsed(file) })
      replayStore.booked(id, book)
    } catch (error) {
      setProblem(error as Error)
    }
  }
  return (
    <div className={styles.file}>
      <button type="button" onClick={exported}>
        Export
      </button>
      <button type="button" disabled={importing.isPending} onClick={() => chooser.current?.click()}>
        Import
      </button>
      <input ref={chooser} type="file" accept="application/json,.json" aria-label="Import a book" className={components.visuallyHidden} onChange={chosen} />
      <Problems error={problem} />
    </div>
  )
}
