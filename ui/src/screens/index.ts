import type { ComponentType } from 'react'
import type { ScreenId } from '../shell/Nav'
import Usage from './Usage'

const Empty = () => null

export const screens: Record<ScreenId, ComponentType> = {
  overview: Empty, usage: Usage, apps: Empty, connections: Empty, blocked: Empty, settings: Empty,
}
