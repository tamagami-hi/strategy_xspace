import { Link, useLocation, useNavigate } from '@tanstack/react-router'
import { type MouseEvent, useEffect, useRef } from 'react'
import { useMe } from '../../api/queries/admin'
import styles from '../../styles/docs.module.css'
import { PageHeader } from '../shell/PageHeader'
import { allText } from './clipboard'
import { CopyAll } from './CopyAll'
import { DocsContents } from './DocsContents'
import { jumpTo } from './jump'
import { MANUAL_IDS, MANUALS } from './manuals'
import { renderManual } from './renderManual'

const RENDERED = MANUALS.map((manual) => renderManual(manual, MANUAL_IDS))
const ALL_TEXT = allText(MANUALS.map((manual, index) => ({ ...manual, title: RENDERED[index].title })))
const COVERS = 'Five manuals: getting started, writing a strategy, the expression language, sweeps and validation, the option simulator'

function inPageTarget(event: MouseEvent<HTMLElement>) {
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
    return null
  }
  const link = event.target instanceof Element ? event.target.closest('a[href^="#"]') : null
  return link?.getAttribute('href')?.slice(1) || null
}

function useArrival(hash: string) {
  const arrivedAt = useRef(hash)
  useEffect(() => {
    if (arrivedAt.current) {
      jumpTo(arrivedAt.current, 'auto')
    }
  }, [])
}

export function DocsPage() {
  const framed = Boolean(useMe().data?.user)
  const navigate = useNavigate()
  useArrival(useLocation().hash)
  function follow(event: MouseEvent<HTMLElement>) {
    const id = inPageTarget(event)
    if (!id || !jumpTo(id)) {
      return
    }
    event.preventDefault()
    void navigate({ to: '/docs', hash: id, replace: true, resetScroll: false, hashScrollIntoView: false })
  }
  return (
    <div className={styles.page} data-framed={framed || undefined}>
      <PageHeader title="Docs" meta={COVERS} actions={<CopyAll text={ALL_TEXT} manuals={MANUALS.length} />} />
      {!framed && (
        <p className={styles.visitor}>
          You are reading without signing in. <Link to="/login">Sign in</Link> to build and run strategies.
        </p>
      )}
      <div className={styles.layout} onClick={follow}>
        <DocsContents manuals={RENDERED} />
        <div className={styles.manuals}>
          {RENDERED.map((manual) => (
            <section key={manual.id} aria-labelledby={manual.id} className={styles.manual}>
              <div className={styles.article} dangerouslySetInnerHTML={{ __html: manual.html }} />
            </section>
          ))}
        </div>
      </div>
    </div>
  )
}
