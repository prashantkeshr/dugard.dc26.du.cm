import { useState } from 'react'
import type { Settings as Prefs } from '../bridge/types'
import { useBridge, useQuery } from '../bridge/context'
import { countryName } from '../map/countries'
import { errorText } from '../lib/errors'
import ErrorNotice from '../shell/ErrorNotice'

const REGIONS = ['AE', 'AU', 'BR', 'CA', 'CN', 'DE', 'FR', 'GB', 'ID', 'IN', 'JP', 'NG', 'PK', 'RU', 'SG', 'US', 'ZA']

export default function Settings() {
  const bridge = useBridge()
  const [asking, setAsking] = useState(false)
  const [link, setLink] = useState('')
  const [note, setNote] = useState<{ bad: boolean; text: string } | null>(null)
  const q = useQuery(() => bridge.settings(), [bridge])
  if (q.error) return <ErrorNotice message={q.error} onRetry={q.reload} />
  const s = q.data
  if (!s) return <p className="text-dim">Loading…</p>
  const failed = (e: unknown) => setNote({ bad: true, text: errorText(e) })
  const save = (patch: Partial<Prefs>) => { setNote(null); bridge.updateSettings(patch).then(q.reload, failed) }
  const check = (key: 'startWithWindows' | 'webAccess', label: string, unavailable = false) => (
    <label className="flex items-center gap-3 py-2 text-sm">
      <input type="checkbox" className="h-4 w-4 accent-accent" checked={s[key]} disabled={unavailable} onChange={() => save({ [key]: !s[key] })} />{label}
    </label>
  )
  return (
    <>
      {note && <p role={note.bad ? 'alert' : 'status'} className={`panel border text-sm ${note.bad ? 'border-bad' : 'border-good'}`}>{note.text}</p>}
      <section className="panel space-y-3">
        {bridge.webLink && !bridge.inApp
          ? check('startWithWindows', 'Start with Windows (change this in the app window)', true)
          : check('startWithWindows', bridge.inApp ? 'Start with Windows, in the tray' : 'Start with Windows')}
        {bridge.webLink && <p className="text-xs text-dim">Once installed, the engine that measures and blocks always starts with Windows. This adds the tray icon.</p>}
        {check('webAccess', 'Allow opening in a web browser on this PC')}
        {bridge.webLink && s.webAccess && (
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <button type="button" className="btn" onClick={() => bridge.webLink!().then(setLink, failed)}>Get a browser link</button>
            {link && <input readOnly aria-label="Browser link" value={link} onFocus={e => e.target.select()} className="field min-w-0 flex-1" />}
            {link && <span className="text-dim">Paste it into a browser on this PC. It works once.</span>}
          </div>
        )}
        <label className="flex flex-wrap items-center gap-3 text-sm">Keep history for
          <select className="field" value={s.historyDays} onChange={e => save({ historyDays: Number(e.target.value) })}>
            {[30, 90, 365].map(d => <option key={d} value={d}>{d} days</option>)}
          </select>
        </label>
        <label className="flex flex-wrap items-center gap-3 text-sm">Your country on the map
          <select className="field" value={s.region} onChange={e => save({ region: e.target.value })}>
            {[...new Set([...REGIONS, s.region])].map(c => <option key={c} value={c}>{countryName(c)}</option>)}
          </select>
        </label>
        {asking ? (
          <p className="flex flex-wrap items-center gap-2 text-sm">Delete all saved history? This cannot be undone.
            <button type="button" className="btn border-bad text-bad" onClick={() => { setAsking(false); bridge.clearHistory().then(() => setNote({ bad: false, text: 'History cleared' }), failed) }}>Yes, delete it</button>
            <button type="button" className="btn" onClick={() => setAsking(false)}>Keep it</button>
          </p>
        ) : <button type="button" className="btn" onClick={() => setAsking(true)}>Clear history</button>}
      </section>
      <section className="panel space-y-2 text-sm">
        <h3 className="font-semibold">What Guard keeps on this PC</h3>
        <p className="text-dim">How much each program downloaded and uploaded{bridge.canBlock ? ', where it connected, and what was blocked' : ''}. Nothing is sent anywhere.</p>
        <h3 className="pt-2 font-semibold">Known limits</h3>
        <ul className="list-disc space-y-1 pl-5 text-dim">
          {bridge.canBlock ? (
            <>
              <li>Apps using their own encrypted DNS, including some browsers, can get past website blocking. Blocking the whole app still works.</li>
              <li>A VPN can override the DNS setting. Guard shows when this happens.</li>
              <li>One address lookup can be shared between programs, so which program asked is a best guess.</li>
              <li>Blocking works only while the engine is running.</li>
              <li>While a list is on, lookups are passed on unencrypted, even if Windows had encrypted them.</li>
              <li>The built-in lists are short, so many ads and trackers still get through.</li>
              <li>Single Windows services cannot be blocked yet. A program may lose its block after it updates.</li>
              <li>Any program running under your account can change these settings, just as this window can.</li>
            </>
          ) : (
            <>
              <li>Nothing is measured while the engine is not running.</li>
              <li>With a VPN on, the same data may be counted twice: once for the program and once for the VPN.</li>
              <li>Traffic with other devices on your own network is counted too.</li>
              <li>Website names are a best guess, and some connections show only an address.</li>
              <li>A program that runs very briefly may show as an unknown program.</li>
              <li>Windows accounts without administrator rights of their own are not supported yet.</li>
            </>
          )}
        </ul>
      </section>
    </>
  )
}
