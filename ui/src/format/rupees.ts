const NANO_PER_PAISA = 1_000_000_000n

function grouped(whole: string) {
  if (whole.length <= 3) {
    return whole
  }
  const last = whole.slice(-3)
  const rest = whole.slice(0, -3)
  const pairs = rest.replace(/\B(?=(\d{2})+(?!\d))/g, ',')
  return `${pairs},${last}`
}

export function formatRupees(paise: number) {
  const rounded = Math.round(paise)
  const sign = rounded < 0 ? '-' : ''
  const absolute = Math.abs(rounded)
  const rupees = Math.floor(absolute / 100)
  const fraction = String(absolute % 100).padStart(2, '0')
  return `${sign}₹${grouped(String(rupees))}.${fraction}`
}

export function formatNanoPaise(text: string) {
  const nano = BigInt(text)
  const half = nano < 0n ? -NANO_PER_PAISA / 2n : NANO_PER_PAISA / 2n
  return formatRupees(Number((nano + half) / NANO_PER_PAISA))
}
