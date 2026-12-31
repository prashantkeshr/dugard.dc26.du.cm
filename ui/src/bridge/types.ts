export type AppId = string
export type Range = 'today' | '7d' | '30d' | '90d'
/** Bytes, or bytes per second for speeds. */
export interface Bytes { down: number; up: number }
export interface AppInfo { id: AppId; name: string; path: string; publisher: string | null; services: string[]; system: boolean; protected: boolean; blocked: boolean; protectedReason?: string | null }
export interface LiveSample { at: number; total: Bytes; apps: (Bytes & { appId: AppId })[] }
export interface Usage { range: Range; since: number; measuredSince?: number | null; total: Bytes; buckets: (Bytes & { start: number; measured?: boolean })[]; byApp: (Bytes & { appId: AppId })[] }
export interface Connection { id: string; appId: AppId; host: string | null; address: string; port: number; protocol: 'tcp' | 'udp'; country: string | null; at: number; blocked: boolean }
export interface BlockEvent { at: number; appId: AppId | null; host: string; reason: 'app' | 'list'; listId: string | null }
export interface Blocklist { id: string; name: string; kind: 'trackers' | 'telemetry'; enabled: boolean; domains: number }
/** region is ISO 3166-1 alpha-2 */
export interface Settings { startWithWindows: boolean; webAccess: boolean; historyDays: number; region: string }
export interface Status { source: 'sample' | 'engine'; protection: 'on' | 'paused' | 'off'; vpnOverridesDns: boolean; canBlock?: boolean; choices?: number; problem?: string | null }
export interface GuardBridge {
  /** false while the engine can only measure */
  readonly canBlock: boolean
  /** true in the native window, which can change what starts with Windows */
  readonly inApp?: boolean
  /** a one-time link for opening the same screens in a browser */
  webLink?(): Promise<string>
  status(): Promise<Status>
  apps(): Promise<AppInfo[]>
  usage(range: Range, appId?: AppId): Promise<Usage>
  connections(limit: number): Promise<Connection[]>
  blockEvents(range: Range): Promise<BlockEvent[]>
  blocklists(): Promise<Blocklist[]>
  settings(): Promise<Settings>
  setAppBlocked(id: AppId, blocked: boolean): Promise<void>
  setListEnabled(id: string, enabled: boolean): Promise<void>
  setProtection(on: boolean): Promise<void>
  updateSettings(patch: Partial<Settings>): Promise<void>
  clearHistory(): Promise<void>
  subscribe(listener: (sample: LiveSample) => void): () => void
}
