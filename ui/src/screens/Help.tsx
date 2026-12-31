import type { ReactNode } from 'react'
import { useBridge, useQuery } from '../bridge/context'

function Part({ title, children }: { title: string; children: ReactNode }) {
  return <section className="panel space-y-2 text-sm"><h3 className="font-semibold">{title}</h3>{children}</section>
}

const List = ({ items }: { items: string[] }) => <ul className="list-disc space-y-1 pl-5 text-dim">{items.map(i => <li key={i}>{i}</li>)}</ul>

const BLOCKING_LIMITS = [
  'Apps using their own encrypted DNS, including some browsers, can get past website blocking. Blocking the whole app still works.',
  'A VPN can override the DNS setting. Guard shows when this happens.',
  'One address lookup can be shared between programs, so which program asked is a best guess.',
  'Blocking works only while the engine is running.',
  'While a list is on, lookups are passed on unencrypted, even if Windows had encrypted them.',
  'The built-in lists are short, so many ads and trackers still get through.',
  'Single Windows services cannot be blocked yet. A program may lose its block after it updates.',
  'Any program running under your account can change these settings, just as this window can.',
]

const MEASURING_LIMITS = [
  'Nothing is measured while the engine is not running.',
  'With a VPN on, the same data may be counted twice: once for the program and once for the VPN.',
  'Traffic with other devices on your own network is counted too.',
  'Website names are a best guess, and some connections show only an address.',
  'A program that runs very briefly may show as an unknown program.',
]

export default function Help() {
  const bridge = useBridge()
  // asking once also tells a fresh bridge whether it can block
  useQuery(() => bridge.status(), [bridge])
  return (
    <>
      <Part title="How it runs">
        <p className="text-dim">The engine is a Windows service. It starts with the PC and keeps measuring and blocking when the window is closed. Closing the window leaves the icon by the clock, which shows the current speed; Quit there closes the window app only.</p>
      </Part>
      <Part title="If the internet stops working">
        <ol className="list-decimal space-y-1 pl-5 text-dim">
          <li>Press Pause protection on the Overview screen, or in the menu of the icon by the clock. This removes all blocking at once.</li>
          <li>Still no internet: restart the PC. Guard puts your DNS servers back when it stops.</li>
          <li>Last resort: in Windows Settings, open Network &amp; internet, your connection, and set DNS server assignment to Automatic.</li>
        </ol>
      </Part>
      <Part title="Your data">
        <p className="text-dim">History and the engine's log are kept in C:\ProgramData\Dhurta Guard, on this PC only. Nothing is sent anywhere. Clear history is in Settings.</p>
      </Part>
      <Part title="Removing Dhurta Guard">
        <p className="text-dim">In Windows Settings, open Apps, Installed apps, and uninstall Dhurta Guard. Blocks are lifted and your DNS servers are put back. History stays unless you tick the box to delete application data.</p>
      </Part>
      <Part title="Known limits">
        <List items={[...(bridge.canBlock ? BLOCKING_LIMITS : MEASURING_LIMITS), 'Only the Windows account that installed Guard can use it, and that account needs administrator rights.']} />
      </Part>
    </>
  )
}
