import { createSampleBridge } from '../src/bridge/sample'
import type { Range } from '../src/bridge/types'
const now = () => new Date('2026-12-31T15:30:00').getTime()
const make = (o = {}) => createSampleBridge({ seed: 7, now, ...o })

test('same seed gives same usage', async () => {
  expect(await make().usage('7d')).toEqual(await make().usage('7d'))
})
test.each([['today',24],['7d',7],['30d',30],['90d',90]] as const)('%s totals add up', async (range: Range, n) => {
  const u = await make().usage(range)
  expect(u.buckets).toHaveLength(n)
  const sum = (a: { down: number }[]) => a.reduce((s, x) => s + x.down, 0)
  expect(u.total.down).toBe(sum(u.byApp))
  expect(u.total.down).toBe(sum(u.buckets))
})
test('empty has no history', async () => {
  const u = await make({ empty: true }).usage('30d')
  expect(u.total).toEqual({ down: 0, up: 0 })
  expect(u.byApp).toEqual([])
})
test('has the special programs', async () => {
  const apps = await make().apps()
  expect(apps.find(a => a.id === 'dns-client')?.protected).toBe(true)
  const long = apps.find(a => a.id === 'long-name')!
  expect(long.publisher).toBeNull()
  expect(long.name.length).toBe(90)
})
test('blocking a program sticks and stops its traffic', async () => {
  vi.useFakeTimers()
  const b = make()
  await b.setAppBlocked('chrome', true)
  expect((await b.apps()).find(a => a.id === 'chrome')?.blocked).toBe(true)
  const seen: number[] = []
  const stop = b.subscribe(s => seen.push(s.apps.find(a => a.appId === 'chrome')!.down))
  vi.advanceTimersByTime(3000)
  expect(seen).toEqual([0, 0, 0])
  stop()
  vi.advanceTimersByTime(3000)
  expect(seen).toHaveLength(3)
  vi.useRealTimers()
})
test('refuses to block a protected program', async () => {
  await expect(make().setAppBlocked('dns-client', true)).rejects.toThrow('Windows needs this to connect')
})
test('fail rejects everything', async () => {
  await expect(make({ fail: true }).apps()).rejects.toThrow()
})
