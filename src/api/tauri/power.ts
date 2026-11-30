import { onResume, onSuspend } from '@marrionesa/plugin-power-monitor'
import type { UnlistenFn } from '@tauri-apps/api/event'

type SystemEventSubscription = (handler: () => void) => Promise<UnlistenFn>

const subscribe = (
  register: SystemEventSubscription,
  callback: unknown,
  eventName: string
): UnlistenFn => {
  const handler = typeof callback === 'function' ? callback as () => void : () => undefined
  let unlisten: UnlistenFn | undefined
  let disposed = false

  void register(handler).then(
    (cleanup) => {
      if (disposed) cleanup()
      else unlisten = cleanup
    },
    (error: unknown) => {
      console.warn(`[tauri] No se pudo registrar el evento ${eventName}: ${String(error)}`)
    }
  )

  // Electron returns cleanup synchronously; defer Tauri's async registration behind
  // this synchronous disposer to preserve the shared frontend contract.
  return () => {
    disposed = true
    unlisten?.()
    unlisten = undefined
  }
}

export const tauriPowerMethods = {
  onSystemSuspend: (callback: unknown): UnlistenFn =>
    subscribe(onSuspend, callback, 'system-suspend'),
  onSystemResume: (callback: unknown): UnlistenFn =>
    subscribe(onResume, callback, 'system-resume'),
}
