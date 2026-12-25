import { meKey, useMe, useSend } from '../../api/queries/admin'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Panel } from './Panel'
import { Problems } from './Problems'

export function ChargesLook() {
  const due = useMe().data?.to_do?.find((each) => each.kind === 'charges_to_check')
  const { ask, question } = useConfirm()
  const look = useSend<{ exchange: string; from: string }, undefined>(
    'POST',
    () => '/api/v1/admin/charges/looked-at',
    (looked) => looked,
    [meKey],
  )
  if (!due) {
    return null
  }
  const { from, to, exchanges } = due
  return (
    <>
      <Panel title="A look at the charges">
        <p>
          {`The charges usually change on 1 April and 1 October, and no row from ${from} to ${to} is entered yet for ${exchanges.join(' and ')}.`}
        </p>
        <div className={styles.tools}>
          {exchanges.map((exchange) => (
            <button
              key={exchange}
              type="button"
              disabled={look.isPending}
              onClick={() =>
                ask(
                  `${exchange}'s charges were looked at and nothing changed from ${from}. The notifications do not ask for them again until the next time.`,
                  () => look.mutate({ exchange, from }),
                )
              }
            >
              {exchange} looked at, nothing changed
            </button>
          ))}
        </div>
      </Panel>
      <Problems error={look.error} />
      {question}
    </>
  )
}
