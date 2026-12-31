import type { Usage } from '../bridge/types'

/** Says what the figures cover: time the engine was off was not measured. */
export default function Coverage({ usage }: { usage: Usage }) {
  if (usage.measuredSince === undefined) return null
  return (
    <p className="text-xs text-dim">
      {usage.measuredSince === null ? 'Nothing has been measured in this period yet.'
        : `Counted only while Dhurta Guard's engine is running, since ${new Date(usage.measuredSince).toLocaleString(undefined, { day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' })}.`}
    </p>
  )
}

export const unmeasured = (bucket: Usage['buckets'][number]) => bucket.measured === false && bucket.start <= Date.now()
