import { invoke } from '@tauri-apps/api/core'
import { expect, it, vi } from 'vitest'
import { getAutostartStatus, setAutostart } from './api'
import type { AutostartChange } from './bindings/AutostartChange'
import { deferred } from './testData'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it.each([false, true])('reopened_read_waits_for_pending_set (rejected = %s)', async (reject) => {
  const pending = deferred<AutostartChange>()
  vi.mocked(invoke).mockReturnValueOnce(pending.promise).mockResolvedValueOnce({ kind: 'disabled' })
  const changing = setAutostart(true)
  const reading = getAutostartStatus()
  await Promise.resolve()
  expect(invoke).toHaveBeenCalledExactlyOnceWith('set_autostart', { enabled: true })
  if (reject) {
    pending.reject(new Error('lost'))
    await expect(changing).rejects.toThrow('lost')
  } else {
    pending.resolve({ status: { kind: 'enabled' }, error: null })
    await changing
  }
  expect(await reading).toEqual({ kind: 'disabled' })
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(invoke).toHaveBeenLastCalledWith('get_autostart_status')
})
