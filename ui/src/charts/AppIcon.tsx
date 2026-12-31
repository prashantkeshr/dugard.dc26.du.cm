/** A stand-in icon: the first letter, tinted from the name so a program keeps its colour. */
export default function AppIcon({ name }: { name: string }) {
  const hue = [...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7)
  return (
    <span aria-hidden className="grid h-10 w-10 shrink-0 place-items-center rounded-xl border font-semibold"
      style={{ backgroundColor: `hsl(${hue} 60% 50% / 0.18)`, borderColor: `hsl(${hue} 60% 55% / 0.45)` }}>
      {name[0]?.toUpperCase()}
    </span>
  )
}
