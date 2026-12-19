import { AnimatePresence, motion, type Variants } from 'framer-motion'
import { Bookmark, Check, CircleHelp, X } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { cn } from '@/lib/cn'
import { useT } from '@/lib/i18n'
import { playSound } from '@/lib/sound'
import { PHOTO_FRAME, Photo } from './Scene'
import { PHOTOS } from './photos'

type DemoKey = 'q' | 'w' | 'e' | 'r' | 'ArrowLeft' | 'ArrowRight'
type Verdict = 'selected' | 'alternative' | 'toReview' | 'rejected'

const GLYPH: Record<DemoKey, string> = { q: 'Q', w: 'W', e: 'E', r: 'R', ArrowLeft: '←', ArrowRight: '→' }
const SHOOT = [PHOTOS.familyKiss, PHOTOS.familyBlurry, PHOTOS.wedding, PHOTOS.eyesClosed, PHOTOS.pregnancy, PHOTOS.beachSunset, PHOTOS.goldenField]
const DEMO: { at: number; key: DemoKey }[] = [
  { at: 1400, key: 'r' },
  { at: 2900, key: 'q' },
]

const CARD: Variants = {
  enter: { opacity: 0, scale: 0.92, y: 10, filter: 'blur(6px)' },
  center: { opacity: 1, scale: 1, x: 0, y: 0, rotate: 0, filter: 'blur(0px)', transition: { type: 'spring', duration: 0.45, bounce: 0 } },
  leave: (k: DemoKey) => ({
    opacity: 0,
    filter: 'blur(4px)',
    ...(k === 'r' || k === 'e'
      ? { y: -90, rotate: -4, scale: 0.96 }
      : k === 'q' || k === 'w'
        ? { y: 90, rotate: 4, scale: 0.96 }
        : { x: k === 'ArrowLeft' ? 70 : -70, scale: 0.96 }),
    transition: { duration: 0.28, ease: [0.4, 0, 1, 1] },
  }),
}

function Keycap({ demoKey, active, label, accent, onPress }: { demoKey: DemoKey; active: boolean; label: string; accent?: string; onPress: () => void }) {
  return (
    <button
      type="button"
      onClick={onPress}
      aria-label={label}
      className={cn(
        'focus-ring flex size-13 items-center justify-center rounded-2xl text-lg font-semibold transition-[background-color,color,box-shadow,scale] duration-150 ease-out',
        active
          ? 'scale-[0.94] bg-[#dfa24e] text-[#16110b] shadow-[inset_0_1px_0_rgba(255,248,232,0.4),0_8px_24px_-6px_rgba(223,162,78,0.8)]'
          : 'bg-white/[0.06] text-white/80 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.1),inset_0_-3px_0_rgba(0,0,0,0.3)] hover:bg-white/[0.1]',
        !active && accent,
      )}
    >
      {GLYPH[demoKey]}
    </button>
  )
}

export function KeysDemo({ onTried }: { onTried: () => void }) {
  const t = useT()
  const [index, setIndex] = useState(0)
  const [stamp, setStamp] = useState<Verdict | null>(null)
  const [pressed, setPressed] = useState<DemoKey | null>(null)
  const [leaving, setLeaving] = useState<DemoKey>('ArrowRight')
  const busy = useRef(false)
  const timers = useRef<number[]>([])

  const clearTimers = useCallback(() => {
    timers.current.forEach((id) => window.clearTimeout(id))
    timers.current = []
  }, [])

  const schedule = useCallback((fn: () => void, ms: number) => {
    const id = window.setTimeout(() => {
      timers.current = timers.current.filter((tId) => tId !== id)
      fn()
    }, ms)
    timers.current.push(id)
    return id
  }, [])

  const press = useCallback(
    (k: DemoKey) => {
      if (busy.current) return
      setPressed(k)
      schedule(() => setPressed((p) => (p === k ? null : p)), 170)
      setLeaving(k)
      if (k === 'ArrowLeft' || k === 'ArrowRight') {
        setIndex((i) => (i + (k === 'ArrowRight' ? 1 : SHOOT.length - 1)) % SHOOT.length)
        return
      }
      busy.current = true
      if (k === 'r') playSound('keep')
      else if (k === 'q') playSound('reject')
      const verdict: Verdict = k === 'r' ? 'selected' : k === 'e' ? 'alternative' : k === 'w' ? 'toReview' : 'rejected'
      setStamp(verdict)
      schedule(() => {
        setStamp(null)
        setIndex((i) => (i + 1) % SHOOT.length)
        busy.current = false
      }, 420)
    },
    [schedule],
  )

  const userPress = useCallback(
    (k: DemoKey) => {
      clearTimers()
      busy.current = false
      press(k)
      if (k === 'q' || k === 'w' || k === 'e' || k === 'r') onTried()
    },
    [clearTimers, onTried, press],
  )

  useEffect(() => {
    DEMO.forEach(({ at, key }) => schedule(() => press(key), at))
    return clearTimers
  }, [clearTimers, press, schedule])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return
      const normalized = e.key.length === 1 ? e.key.toLowerCase() : e.key
      if (normalized in GLYPH) {
        e.preventDefault()
        userPress(normalized as DemoKey)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [userPress])

  const next = (n: number) => SHOOT[(index + n) % SHOOT.length]

  const stampStyle =
    stamp === 'selected'
      ? { overlay: 'bg-success/25 shadow-[inset_0_0_0_3px_rgba(52,199,89,0.9)]', pill: 'bg-success text-[#0b1f10]', Icon: Check, text: t('verdict.selected') }
      : stamp === 'alternative'
        ? { overlay: 'bg-sky-500/20 shadow-[inset_0_0_0_3px_rgba(56,189,248,0.85)]', pill: 'bg-sky-400 text-[#071a26]', Icon: Bookmark, text: t('verdict.alternative') }
        : stamp === 'toReview'
          ? { overlay: 'bg-amber-500/20 shadow-[inset_0_0_0_3px_rgba(251,191,36,0.85)]', pill: 'bg-amber-400 text-[#1c1404]', Icon: CircleHelp, text: t('verdict.toReview') }
          : { overlay: 'bg-danger/25 shadow-[inset_0_0_0_3px_rgba(255,91,79,0.9)]', pill: 'bg-danger text-[#2a0705]', Icon: X, text: t('verdict.rejected') }

  return (
    <div className="flex items-center justify-center gap-16 short:scale-[0.8]">
      <div className="relative h-[320px] w-[240px]">
        <div aria-hidden className={cn('absolute inset-0 translate-x-5 rotate-[5deg] scale-[0.9] rounded-[24px] opacity-35', PHOTO_FRAME)}>
          <Photo src={next(2)} />
        </div>
        <div aria-hidden className={cn('absolute inset-0 translate-x-2.5 rotate-[2.5deg] scale-[0.95] rounded-[24px] opacity-60', PHOTO_FRAME)}>
          <Photo src={next(1)} />
        </div>
        <AnimatePresence initial={false} custom={leaving}>
          <motion.div
            key={index}
            custom={leaving}
            variants={CARD}
            initial="enter"
            animate="center"
            exit="leave"
            className={cn('absolute inset-0 rounded-[24px]', PHOTO_FRAME)}
          >
            <Photo src={SHOOT[index]} />
            <AnimatePresence>
              {stamp && (
                <motion.div
                  key={stamp}
                  className={cn('absolute inset-0 flex items-center justify-center rounded-[24px]', stampStyle.overlay)}
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  exit={{ opacity: 0 }}
                  transition={{ duration: 0.15 }}
                >
                  <motion.span
                    className={cn('inline-flex h-9 items-center gap-1.5 rounded-full px-4 text-[14px] font-semibold shadow-lg', stampStyle.pill)}
                    initial={{ scale: 0.25, filter: 'blur(4px)' }}
                    animate={{ scale: 1, filter: 'blur(0px)' }}
                    transition={{ type: 'spring', duration: 0.3, bounce: 0 }}
                  >
                    <stampStyle.Icon className="size-4" strokeWidth={3} />
                    {stampStyle.text}
                  </motion.span>
                </motion.div>
              )}
            </AnimatePresence>
          </motion.div>
        </AnimatePresence>
      </div>

      {/* Unified Option A keyboard layout: Q/W/E/R for 4-tier curation, ←/→ for navigation */}
      <div className="flex flex-col items-center gap-5" role="group" aria-label={t('onboarding.keys.title')}>
        <div className="flex items-start gap-2.5">
          {(
            [
              { k: 'q', label: t('verdict.rejected'), cls: 'text-rose-300' },
              { k: 'w', label: t('verdict.toReview'), cls: 'text-amber-300' },
              { k: 'e', label: t('verdict.alternative'), cls: 'text-sky-300' },
              { k: 'r', label: t('verdict.selected'), cls: 'text-[#f0ca8e]' },
            ] as const
          ).map(({ k, label, cls }) => (
            <div key={k} className="flex flex-col items-center gap-1.5">
              <Keycap demoKey={k} label={label} active={pressed === k} onPress={() => userPress(k)} />
              <span className={cn('text-[12px] font-medium', cls)}>{label}</span>
            </div>
          ))}
        </div>
        <div className="flex items-center gap-2.5">
          <span className="w-16 text-right text-[12px] text-white/45">{t('onboarding.keys.prev')}</span>
          <Keycap demoKey="ArrowLeft" label={t('onboarding.keys.prev')} active={pressed === 'ArrowLeft'} onPress={() => userPress('ArrowLeft')} />
          <Keycap demoKey="ArrowRight" label={t('onboarding.keys.next')} active={pressed === 'ArrowRight'} onPress={() => userPress('ArrowRight')} />
          <span className="w-16 text-left text-[12px] text-white/45">{t('onboarding.keys.next')}</span>
        </div>
      </div>
    </div>
  )
}
