const PAISE_PER_RUPEE = 100
const RUPEES = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 2 })

export function strikeText(paise: number) {
  return RUPEES.format(paise / PAISE_PER_RUPEE)
}
