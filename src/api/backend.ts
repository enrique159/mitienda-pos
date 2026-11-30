export type BackendApi = typeof import('./electron')

export type BackendMode = 'electron' | 'tauri'

export const getBackendMode = (): BackendMode => {
  const backend = import.meta.env.VITE_BACKEND

  if (backend === undefined || backend === '') return 'electron'
  if (backend === 'electron' || backend === 'tauri') return backend

  throw new Error(`Backend no soportado: ${backend}`)
}
