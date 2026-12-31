import { createEngineBridge, httpCall, tauriCall } from './engine'
import { createSampleBridge } from './sample'
import type { GuardBridge } from './types'

/** Sample data is only for a page that no engine served and that is not the native window. */
export function pickBridge(): GuardBridge {
  if ('__TAURI_INTERNALS__' in globalThis) return createEngineBridge(tauriCall, true)
  if (document.querySelector('meta[name="guard-engine"]')) return createEngineBridge(httpCall)
  return createSampleBridge()
}
