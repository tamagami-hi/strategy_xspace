import { useMutation, useQueryClient } from '@tanstack/react-query'
import { sendJson } from '../client'
import { isGone } from '../gone'
import { usageKey, useToken } from './admin'
import { jobsKey, runListKey } from './runs'
import { strategiesKey } from './strategies'

export type Removable = 'runs' | 'sweeps' | 'analyses' | 'strategies'

const SHOWN_BY = [runListKey, ['runs'], ['sweeps'], ['analyses'], strategiesKey, jobsKey, ['shared'], ['compare'], usageKey]

export function useRemoval(what: Removable, id: string, done: () => unknown) {
  const client = useQueryClient()
  const token = useToken()
  const readAgain = () => Promise.all(SHOWN_BY.map((queryKey) => client.invalidateQueries({ queryKey })))
  return useMutation({
    mutationFn: async (search: string) => sendJson<void>('DELETE', `/api/v1/${what}/${id}${search}`, await token()),
    onSuccess: async () => {
      await done()
      client.removeQueries({ queryKey: [what, id] })
      await readAgain()
    },
    onError: (error) => (isGone(error) ? readAgain() : undefined),
  })
}

export type Removal = Pick<ReturnType<typeof useRemoval>, 'isPending' | 'error'>
