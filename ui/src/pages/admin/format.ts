const UNITS = ['KiB', 'MiB', 'GiB', 'TiB']
const STEP = 1024
export const BYTES_PER_GIB = STEP ** 3

export function bytesText(bytes: number) {
  if (bytes < STEP) {
    return `${bytes} B`
  }
  const power = Math.min(Math.floor(Math.log(bytes) / Math.log(STEP)), UNITS.length)
  return `${(bytes / STEP ** power).toFixed(2)} ${UNITS[power - 1]}`
}
