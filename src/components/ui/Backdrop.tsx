import { type ReactNode, useEffect, useRef } from 'react'

export function Backdrop({ children, still = false }: { children?: ReactNode; still?: boolean } = {}) {
  const ref = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const el = ref.current
    if (!el || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
    let frame = 0
    let tx = 0
    let ty = 0
    let x = 0
    let y = 0
    const onMove = (e: PointerEvent) => {
      tx = e.clientX / window.innerWidth - 0.5
      ty = e.clientY / window.innerHeight - 0.5
      if (!frame) frame = requestAnimationFrame(tick)
    }
    const tick = () => {
      x += (tx - x) * 0.05
      y += (ty - y) * 0.05
      el.style.setProperty('--px', x.toFixed(4))
      el.style.setProperty('--py', y.toFixed(4))
      frame = Math.abs(tx - x) + Math.abs(ty - y) > 0.0005 ? requestAnimationFrame(tick) : 0
    }
    window.addEventListener('pointermove', onMove)
    return () => {
      window.removeEventListener('pointermove', onMove)
      cancelAnimationFrame(frame)
    }
  }, [])

  return (
    <div ref={ref} className={still ? 'ambient ambient-still' : 'ambient'} aria-hidden>
      <div className="ambient-layer">
        {children ?? (
          <>
            <span className="ambient-glow ambient-glow-1" />
            <span className="ambient-glow ambient-glow-2" />
          </>
        )}
      </div>
      <span className="ambient-grain" />
      <span className="ambient-vignette" />
    </div>
  )
}
