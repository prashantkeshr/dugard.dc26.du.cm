import { useLayoutEffect, useRef, useState } from 'react'
import { useBridge } from '../bridge/context'
import { runCommand } from './commands'

export default function Terminal({ onDone }: { onDone: () => void }) {
  const bridge = useBridge()
  const [input, setInput] = useState('')
  const [lines, setLines] = useState<{ id: number; command: string; answer: string }[]>([])
  const log = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => { if (log.current) log.current.scrollTop = log.current.scrollHeight }, [lines])
  const submit = async () => {
    const command = input.trim()
    if (!command) return
    setInput('')
    if (command.toLowerCase() === 'clear') return setLines([])
    const id = Date.now() + Math.random()
    setLines(all => [...all.slice(-49), { id, command, answer: 'Working…' }])
    const answer = await runCommand(command, bridge)
    setLines(all => all.map(l => (l.id === id ? { ...l, answer } : l)))
    onDone()
  }
  return (
    <section className="panel space-y-2 font-mono text-sm">
      <h3 className="font-sans font-semibold">Terminal</h3>
      <div ref={log} role="log" className="max-h-48 overflow-y-auto">
        {lines.map(l => <div key={l.id}><p className="text-dim">&gt; {l.command}</p><p className="whitespace-pre-line">{l.answer}</p></div>)}
      </div>
      <form onSubmit={e => { e.preventDefault(); void submit() }}>
        <input aria-label="Command" value={input} onChange={e => setInput(e.target.value)} placeholder="Type help" autoComplete="off" spellCheck={false} className="field w-full" />
      </form>
    </section>
  )
}
