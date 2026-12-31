import { Component, type ReactNode } from 'react'

/** Keeps the menu usable if one screen cannot draw what the engine sent. */
export default class ScreenBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false }
  static getDerivedStateFromError() { return { failed: true } }
  render() {
    if (!this.state.failed) return this.props.children
    return <p role="alert" className="panel border border-bad text-sm">This screen could not be shown. Choose another one, or open it again.</p>
  }
}
