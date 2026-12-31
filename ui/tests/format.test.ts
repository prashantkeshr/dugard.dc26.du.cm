import { formatBytes, formatSpeed } from '../src/lib/format'
test.each([[0,'0 B'],[1023,'1023 B'],[1024,'1.0 KB'],[1024*1024-1,'1.0 MB'],[3.1*1024**3,'3.1 GB'],[NaN,'0 B'],[-1,'0 B']])('formatBytes(%s)', (n, s) => {
  expect(formatBytes(n as number)).toBe(s)
})
test('formatSpeed', () => expect(formatSpeed(2.4 * 1024 ** 2)).toBe('2.4 MB/s'))
