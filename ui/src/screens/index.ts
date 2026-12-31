import type { ComponentType } from 'react'
import type { ScreenId } from '../shell/Nav'
import Usage from './Usage'
import Overview from './Overview'
import Apps from './Apps'

const Empty = () => null

export const screens: Record<ScreenId, ComponentType> = {
  overview: Overview, usage: Usage, apps: Apps, connections: Empty, blocked: Empty, settings: Empty,
}
