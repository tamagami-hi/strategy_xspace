const LEFT_OUT = ['left out: an exit had no price', 'left out: held across a split or bonus']

export function leftOutLabel(metrics: { labels?: readonly string[] } | null | undefined) {
  const said = (metrics?.labels ?? []).filter((label) => LEFT_OUT.some((ending) => label.endsWith(ending)))
  return said.length === 0 ? undefined : said.join('; ')
}
