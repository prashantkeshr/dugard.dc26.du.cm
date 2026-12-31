import type { GuardBridge, Range } from '../bridge/types'
import { errorText } from '../lib/errors'
import { formatBytes } from '../lib/format'
import { withDisplayNames } from '../lib/names'

const HELP = 'Commands: help, usage [today|7d|30d|90d], top, block <program>, allow <program>, pause, resume, clear'

export async function runCommand(line: string, bridge: GuardBridge): Promise<string> {
  const [command = '', ...rest] = line.trim().split(/\s+/)
  const arg = rest.join(' ')
  try {
    switch (command.toLowerCase()) {
      case '': case 'clear': return ''
      case 'help': return HELP
      case 'usage': {
        const range = (arg || 'today') as Range
        if (!['today', '7d', '30d', '90d'].includes(range)) return 'Use today, 7d, 30d or 90d'
        const u = await bridge.usage(range)
        return `${range}: ${formatBytes(u.total.down)} down, ${formatBytes(u.total.up)} up`
      }
      case 'top': {
        const [u, apps] = await Promise.all([bridge.usage('today'), bridge.apps()])
        const rows = [...u.byApp].sort((a, b) => b.down + b.up - a.down - a.up).slice(0, 5)
        return rows.map(r => `${apps.find(a => a.id === r.appId)?.name ?? r.appId}: ${formatBytes(r.down + r.up)}`).join('\n') || 'No data yet'
      }
      case 'block': case 'allow': {
        const apps = withDisplayNames(await bridge.apps())
        const confirmed = /\s+confirm$/i.test(arg)
        const name = arg.replace(/\s+confirm$/i, '')
        const want = name.toLowerCase()
        const exact = apps.find(a => a.id === want || a.name.toLowerCase() === want)
        const partial = want ? apps.filter(a => a.name.toLowerCase().includes(want)) : []
        if (!exact && partial.length > 1) return `"${name}" matches ${partial.map(a => a.name).join(', ')}. Type more of the name`
        const app = exact ?? partial[0]
        if (!app) return `No program called "${name}"`
        const block = command.toLowerCase() === 'block'
        if (block && app.system && !app.protected && !confirmed) return `${app.name} is part of Windows. Blocking it can stop updates or other features. Type: block ${name} confirm`
        await bridge.setAppBlocked(app.id, block)
        return `${block ? 'Blocked' : 'Allowed'} ${app.name}`
      }
      case 'pause': await bridge.setProtection(false); return 'Protection paused'
      case 'resume': await bridge.setProtection(true); return 'Protection resumed'
      default: return `Unknown command "${command}". ${HELP}`
    }
  } catch (e) {
    return errorText(e)
  }
}
