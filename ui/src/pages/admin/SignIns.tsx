import { useSignIns } from '../../api/queries/admin'
import { istDateTime } from '../../format/time'
import { Problems } from './Problems'
import { WideTable } from './WideTable'

export function SignIns({ username }: { username: string }) {
  const { rows, read, error } = useSignIns(username)
  return (
    <>
      <Problems error={error} />
      <WideTable label={`Sign-ins of ${username}`} empty={read && rows.length === 0 ? 'No sign-in is recorded' : undefined}>
        <thead>
          <tr>
            <th>When</th>
            <th>Result</th>
            <th>Google email</th>
            <th>Address</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id}>
              <td>{istDateTime(row.at_ts)}</td>
              <td>{row.action === 'sign_in' ? 'signed in' : 'refused'}</td>
              <td>{row.access_email ?? ''}</td>
              <td>{row.address ?? ''}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
    </>
  )
}
