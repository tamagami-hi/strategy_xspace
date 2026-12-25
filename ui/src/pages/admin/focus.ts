export function focusFirstEmpty(form: HTMLFormElement | null) {
  const inputs = Array.from(form?.querySelectorAll<HTMLInputElement>('input') ?? [])
  ;(inputs.find((input) => input.value === '') ?? inputs[0])?.focus()
}
