const LEFT_OUT = 'left out: an exit had no price'

export function leftOutLabel(metrics: { labels?: readonly string[] } | null | undefined) {
  return metrics?.labels?.find((label) => label.endsWith(LEFT_OUT))
}
