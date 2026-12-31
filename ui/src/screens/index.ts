import type { ComponentType } from 'react'
import type { ScreenId } from '../shell/Nav'

const Empty = () => null

export const screens: Record<ScreenId, ComponentType> = {
  overview: Empty, usage: Empty, apps: Empty, connections: Empty, blocked: Empty, settings: Empty,
}
