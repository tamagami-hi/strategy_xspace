import { useNavigate } from '@tanstack/react-router'
import { type KeyboardEvent, useCallback, useEffect, useId, useState } from 'react'
import { useAnalysisList } from '../../api/queries/analysisList'
import { useRunList } from '../../api/queries/runs'
import { useStrategies } from '../../api/queries/strategies'
import { useSweepList } from '../../api/queries/sweeps'
import { Dialog } from '../../components/Dialog'
import { SearchIcon } from '../../components/icons'
import styles from '../../styles/search.module.css'
import { type Found, searchItems } from './searchItems'

const APPLE = /Mac|iPhone|iPad/

function useShortcut(open: () => void) {
  useEffect(() => {
    function onKey(event: globalThis.KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        open()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [open])
}

function useNamed() {
  const runs = useRunList()
  const sweeps = useSweepList()
  const strategies = useStrategies()
  const analyses = useAnalysisList()
  const reads = [runs, sweeps, strategies, analyses]
  const failed = reads.find((each) => each.isError && each.data === undefined)
  return {
    named: {
      runs: runs.data ?? [],
      sweeps: sweeps.data ?? [],
      strategies: strategies.data?.items ?? [],
      analyses: analyses.data ?? [],
    },
    failed: failed?.error?.message ?? null,
    reading: reads.some((each) => each.isPending && each.fetchStatus !== 'idle'),
  }
}

function Results({ found, chosen, id, onOpen }: { found: Found[]; chosen: number; id: string; onOpen: (found: Found) => void }) {
  return (
    <ul role="listbox" id={id} aria-label="Results" className={styles.results}>
      {found.map((each, index) => (
        <li
          key={each.key}
          id={`${id}-${index}`}
          role="option"
          aria-selected={index === chosen}
          className={styles.result}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onOpen(each)}
        >
          <span className={styles.resultName}>{each.name}</span>
          <span className={styles.resultDetail}>{each.detail}</span>
        </li>
      ))}
    </ul>
  )
}

function SearchDialog({ admin, onClose }: { admin: boolean; onClose: () => void }) {
  const [query, setQuery] = useState('')
  const [chosen, setChosen] = useState(0)
  const navigate = useNavigate()
  const id = useId()
  const { named, failed, reading } = useNamed()
  const found = searchItems(query, admin, named)
  const at = Math.min(chosen, found.length - 1)
  function open(each: Found) {
    onClose()
    void navigate({ href: each.href })
  }
  function onKey(event: KeyboardEvent<HTMLInputElement>) {
    const moves: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1 }
    if (event.key in moves && found.length > 0) {
      event.preventDefault()
      setChosen((moves[event.key] + found.length) % found.length)
    } else if (event.key === 'Enter' && found[at]) {
      event.preventDefault()
      open(found[at])
    }
  }
  return (
    <Dialog title="Search" open onClose={onClose}>
      <input
        type="search"
        role="combobox"
        aria-label="Search pages and results"
        aria-expanded={found.length > 0}
        aria-controls={`${id}-results`}
        aria-autocomplete="list"
        aria-activedescendant={found[at] ? `${id}-results-${at}` : undefined}
        placeholder="Pages, runs, sweeps, strategies, analyses"
        autoComplete="off"
        data-autofocus
        value={query}
        onChange={(event) => {
          setQuery(event.target.value)
          setChosen(0)
        }}
        onKeyDown={onKey}
      />
      {failed && <p className={styles.searchNote}>Runs, sweeps, strategies and analyses could not be read: {failed}</p>}
      {reading && <p className={styles.searchNote}>Reading runs, sweeps, strategies and analyses…</p>}
      <Results found={found} chosen={at} id={`${id}-results`} onOpen={open} />
      {found.length === 0 && <p className={styles.searchNote}>Nothing matches "{query.trim()}"</p>}
    </Dialog>
  )
}

export function Search({ admin }: { admin: boolean }) {
  const [open, setOpen] = useState(false)
  useShortcut(useCallback(() => setOpen(true), []))
  const keys = APPLE.test(globalThis.navigator?.platform ?? '') ? '⌘ K' : 'Ctrl K'
  return (
    <>
      <button
        type="button"
        className={styles.search}
        aria-label="Search"
        aria-keyshortcuts="Control+K Meta+K"
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        <SearchIcon />
        <span className={styles.searchHint} aria-hidden="true">
          Search pages, runs, sweeps, strategies
        </span>
        <kbd aria-hidden="true">{keys}</kbd>
      </button>
      {open && <SearchDialog admin={admin} onClose={() => setOpen(false)} />}
    </>
  )
}
