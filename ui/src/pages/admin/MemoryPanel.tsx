import type { MemoryFigures, MemoryUnknown } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { bytesText } from './format'
import { WideTable } from './WideTable'

const UNKNOWN: Record<MemoryUnknown, string> = {
  cgroup_v1: 'unknown: the host runs cgroup v1',
  no_cgroup: 'unknown: no cgroup is mounted',
  no_container_cgroup: 'unknown: the app runs outside a container',
  no_memory_peak: 'unknown: this kernel keeps no peak (Linux 5.19 and later do)',
  unreadable: 'unknown: the file could not be read',
  jemalloc_unread: 'unknown: jemalloc did not answer',
}

type Value = { text: string; measured: boolean }

function figure(bytes: number | null, why: MemoryUnknown | null): Value {
  if (bytes !== null) {
    return { text: bytesText(bytes), measured: true }
  }
  return { text: why === null ? 'unknown' : UNKNOWN[why], measured: false }
}

function Row({ label, value }: { label: string; value: Value }) {
  return (
    <tr>
      <th scope="row">{label}</th>
      <td className={value.measured ? styles.figure : undefined}>{value.text}</td>
    </tr>
  )
}

const ALLOCATORS: Record<MemoryFigures['allocator'], string> = {
  system: "the system's (glibc)",
  jemalloc: 'jemalloc',
  mimalloc: 'mimalloc',
}

export function MemoryPanel({ memory }: { memory: MemoryFigures }) {
  const jemalloc = memory.allocator === 'jemalloc'
  const named = ALLOCATORS[memory.allocator]
  return (
    <fieldset className={styles.panel}>
      <legend>Memory</legend>
      <WideTable>
        <tbody>
          <Row label="In use now" value={figure(memory.current_bytes, memory.current_unknown)} />
          <Row
            label="Peak since the container started"
            value={figure(memory.peak_bytes, memory.peak_unknown)}
          />
          <Row
            label="Allocator"
            value={{ text: named, measured: false }}
          />
          {jemalloc && (
            <>
              <Row label="Allocated" value={figure(memory.allocated_bytes, memory.allocator_unknown)} />
              <Row label="Resident" value={figure(memory.resident_bytes, memory.allocator_unknown)} />
            </>
          )}
        </tbody>
      </WideTable>
    </fieldset>
  )
}
