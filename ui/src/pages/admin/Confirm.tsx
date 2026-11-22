import { useState } from 'react'
import { Dialog } from '../../components/Dialog'

interface Asked {
  what: string
  act: () => void
}

export function useConfirm() {
  const [asked, setAsked] = useState<Asked | null>(null)
  function ask(what: string, act: () => void) {
    setAsked({ what, act })
  }
  function cancel() {
    setAsked(null)
  }
  function confirm() {
    asked?.act()
    setAsked(null)
  }
  const question = asked && (
    <Dialog
      alert
      title="Confirm the change"
      label="Confirm the change"
      open
      onClose={cancel}
      actions={
        <>
          <button type="button" data-variant="primary" onClick={confirm}>
            Confirm
          </button>
          <button type="button" data-autofocus onClick={cancel}>
            Cancel
          </button>
        </>
      }
    >
      <p>{asked.what}</p>
    </Dialog>
  )
  return { ask, question }
}
