import { useState } from 'react'
import { givenKey, stillChosen, useSendToEach } from '../../api/queries/sharing'
import type { StrategyFull } from '../../api/types/strategies'
import { Choose } from '../../builder/fields'
import { UserPicker } from '../../components/UserPicker'
import styles from '../../styles/builder.module.css'
import { Told } from '../share/Told'

export function GiveCopy({ detail, version }: { detail: StrategyFull; version: number }) {
  const give = useSendToEach([givenKey])
  const [chosen, setChosen] = useState<readonly string[]>([])
  const [picked, setPicked] = useState(String(version))
  const options = detail.versions.map(({ version: each }) => [String(each), `version ${each}`] as const)
  function send() {
    const copied = Number(picked)
    const sending = {
      path: `/api/v1/strategies/${detail.id}/copy`,
      usernames: chosen,
      body: (username: string) => ({ grantee_username: username, version: copied }),
      done: (username: string) => `${username} has a copy of version ${copied}`,
    }
    give.mutate(sending, { onSuccess: (outcomes) => setChosen(stillChosen(outcomes)) })
  }
  return (
    <fieldset className={styles.section}>
      <legend>Give a copy</legend>
      <UserPicker label="Give it to" chosen={chosen} onChange={setChosen} />
      <div className={styles.row}>
        <Choose label="Version" value={picked} options={options} onChange={setPicked} />
        <button type="button" data-variant="primary" disabled={chosen.length === 0 || give.isPending} onClick={send}>
          Give a copy
        </button>
      </div>
      <p className={styles.note}>Each gets a strategy of their own that names you, and is told in the app.</p>
      <Told outcomes={give.data} />
    </fieldset>
  )
}
