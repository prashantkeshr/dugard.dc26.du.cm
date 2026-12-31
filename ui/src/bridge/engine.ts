/** The real engine, reached through `call`: a pipe in the native window, HTTP in a browser. */
import { invoke } from '@tauri-apps/api/core'
import type { GuardBridge, LiveSample, Status } from './types'

export type Call = (method: string, params: Record<string, unknown>) => Promise<unknown>

export const tauriCall: Call = (method, params) => invoke('guard', { method, params })

export const httpCall: Call = async (method, params) => {
  const response = await fetch(`/api/${method}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(params) })
  const answer = await response.json().catch(() => ({ error: 'Dhurta Guard sent an answer that could not be read' }))
  if ('error' in answer) throw new Error(answer.error)
  return answer.ok
}

export function createEngineBridge(call: Call, inApp = false): GuardBridge {
  const ask = <T>(method: string, params: Record<string, unknown> = {}) => call(method, params) as Promise<T>
  // the engine says whether it can block; until it answers, assume not
  let canBlock = false
  return {
    inApp,
    get canBlock() { return canBlock },
    status: async () => {
      const status = await ask<Status>('status')
      canBlock = status.canBlock === true
      return status
    },
    apps: () => ask('apps'),
    usage: (range, appId) => ask('usage', { range, appId }),
    connections: limit => ask('connections', { limit }),
    blockEvents: range => ask('blockEvents', { range }),
    blocklists: () => ask('blocklists'),
    settings: () => ask('settings'),
    setAppBlocked: (id, blocked) => ask('setAppBlocked', { id, blocked }),
    setListEnabled: (id, enabled) => ask('setListEnabled', { id, enabled }),
    setProtection: on => ask('setProtection', { on }),
    updateSettings: patch => ask('updateSettings', { patch }),
    clearHistory: () => ask('clearHistory'),
    webLink: () => ask('webLink'),
    subscribe(listener) {
      let stopped = false
      let timer: ReturnType<typeof setTimeout>
      const poll = async () => {
        try {
          const sample = await ask<LiveSample>('live')
          // at 0 means the engine has not measured anything yet
          if (!stopped && sample.at > 0) listener(sample)
        } catch { /* no sample: the screens say "Waiting" */ }
        if (!stopped) timer = setTimeout(poll, 1000)
      }
      timer = setTimeout(poll, 1000)
      return () => { stopped = true; clearTimeout(timer) }
    },
  }
}
