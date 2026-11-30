export const getVersion = async (callback: any) => window.electron.getVersion(callback)
export const openExternalLink = async (url: string) => window.electron.openExternalLink(url)

export const onSystemSuspend = (callback: () => void): (() => void) =>
  window.electron.onSystemSuspend(callback) ?? (() => {})

export const onSystemResume = (callback: () => void): (() => void) =>
  window.electron.onSystemResume(callback) ?? (() => {})
