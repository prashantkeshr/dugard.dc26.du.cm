import type { ComponentType } from 'react'
import type { ScreenId } from '../shell/Nav'
import Usage from './Usage'
import Blocked from './Blocked'
import Settings from './Settings'
import Help from './Help'
import Connections from './Connections'
import Overview from './Overview'
import Apps from './Apps'


export const screens: Record<ScreenId, ComponentType> = {
  overview: Overview, usage: Usage, apps: Apps, connections: Connections, blocked: Blocked, settings: Settings, help: Help,
}
