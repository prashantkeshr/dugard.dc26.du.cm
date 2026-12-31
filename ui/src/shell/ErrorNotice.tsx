export default function ErrorNotice({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div role="alert" className="panel flex flex-wrap items-center gap-3 border border-bad">
      <p className="flex-1 text-sm">{message}. Nothing is shown until it answers again.</p>
      {onRetry && <button type="button" className="btn" onClick={onRetry}>Try again</button>}
    </div>
  )
}
