import { createTauriBackend } from './tauri'
import { getBackendMode } from './backend'

export type { BackendApi, BackendMode } from './backend'

export const initializeBackend = (): void => {
  if (getBackendMode() === 'tauri') {
    window.electron = createTauriBackend()
  }
}
