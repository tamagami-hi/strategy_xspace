import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { MemoryFigures } from '../../../src/api/types/admin'
import { MemoryPanel } from '../../../src/pages/admin/MemoryPanel'

const MIB = 1024 ** 2
const known: MemoryFigures = {
  current_bytes: 300 * MIB,
  current_unknown: null,
  peak_bytes: 1252 * MIB,
  peak_unknown: null,
  allocator: 'system',
  allocated_bytes: null,
  resident_bytes: null,
  allocator_unknown: null,
}

function value(label: string) {
  const row = screen.getByRole('row', { name: new RegExp(`^${label}`) })
  return within(row).getByRole('cell').textContent
}

describe('MemoryPanel', () => {
  it('reads the known figures in bytes and names the allocator', () => {
    render(<MemoryPanel memory={known} />)
    expect(screen.getByRole('group', { name: 'Memory' })).toBeInTheDocument()
    expect(value('In use now')).toBe('300.00 MiB')
    expect(value('Peak since the container started')).toBe('1.22 GiB')
    expect(value('Allocator')).toBe("the system's (glibc)")
    expect(screen.queryByRole('row', { name: /^Allocated/ })).toBeNull()
  })

  it('shows what jemalloc holds when it is the allocator', () => {
    render(<MemoryPanel memory={{ ...known, allocator: 'jemalloc', allocated_bytes: 200 * MIB, resident_bytes: 250 * MIB }} />)
    expect(value('Allocator')).toBe('jemalloc')
    expect(value('Allocated')).toBe('200.00 MiB')
    expect(value('Resident')).toBe('250.00 MiB')
  })

  it('names mimalloc and shows no allocator figures of its own', () => {
    render(<MemoryPanel memory={{ ...known, allocator: 'mimalloc' }} />)
    expect(value('Allocator')).toBe('mimalloc')
    expect(screen.queryByText('Allocated')).toBeNull()
    expect(screen.queryByText('Resident')).toBeNull()
  })

  it.each([
    ['cgroup_v1', 'unknown: the host runs cgroup v1'],
    ['no_cgroup', 'unknown: no cgroup is mounted'],
    ['no_container_cgroup', 'unknown: the app runs outside a container'],
    ['unreadable', 'unknown: the file could not be read'],
  ] as const)('words the unknown %s and never reads 0 B', (why, words) => {
    render(
      <MemoryPanel memory={{ ...known, current_bytes: null, current_unknown: why, peak_bytes: null, peak_unknown: why }} />,
    )
    expect(value('In use now')).toBe(words)
    expect(value('Peak since the container started')).toBe(words)
    expect(screen.queryByText(/0 B/)).toBeNull()
  })

  it('says when the kernel keeps no peak, and when jemalloc did not answer', () => {
    const unread = {
      ...known,
      peak_bytes: null,
      peak_unknown: 'no_memory_peak' as const,
      allocator: 'jemalloc' as const,
      allocator_unknown: 'jemalloc_unread' as const,
    }
    render(<MemoryPanel memory={unread} />)
    expect(value('Peak since the container started')).toBe(
      'unknown: this kernel keeps no peak (Linux 5.19 and later do)',
    )
    expect(value('Allocated')).toBe('unknown: jemalloc did not answer')
    expect(value('Resident')).toBe('unknown: jemalloc did not answer')
    expect(screen.queryByText(/0 B|null/)).toBeNull()
  })
})
