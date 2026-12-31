const PATHS: Record<string, string> = {
  overview: 'M4 13a8 8 0 0 1 16 0M12 13l4-4M4 17h16',
  usage: 'M5 20V11M12 20V4M19 20v-6',
  apps: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
  connections: 'M6 6h.01M18 8h.01M9 18h.01M6 6l12 2M6 6l3 12M18 8 9 18',
  blocked: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM6 6l12 12',
  settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4',
  help: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 17h.01',
}

export function Icon({ name }: { name: string }) {
  return (
    <svg aria-hidden viewBox="0 0 24 24" className="h-[18px] w-[18px] shrink-0" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
      <path d={PATHS[name]} />
    </svg>
  )
}

export function Shield({ className = '' }: { className?: string }) {
  return (
    <svg aria-hidden viewBox="0 0 32 36" className={className}>
      <path d="M16 2 3 7v10c0 9 6 14.500 13 17 7-2.500 13-8 13-17V7z" fill="currentColor" fillOpacity=".18" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
      <path d="M8 19h4l3-7 4 12 2-5h3" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}
