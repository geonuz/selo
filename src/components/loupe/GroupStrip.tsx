import { Award } from 'lucide-react'
import { memo, useEffect, useRef } from 'react'
import { DecisionDot } from '@/components/ui/Decision'
import { cn } from '@/lib/cn'
import { formatNumber } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { useReviewStore } from '@/store/review-store'

const GROUP_STRIP_WINDOW = 21

const GroupStripTile = memo(function GroupStripTile({
  id,
  index,
  isBest,
  isCurrent,
}: {
  id: string
  index: number
  isBest: boolean
  isCurrent: boolean
}) {
  const t = useT()
  const p = useReviewStore((s) => s.photos[id])
  if (!p) return null
  return (
    <button
      type="button"
      data-frame={id}
      onClick={() => useReviewStore.getState().focus(id)}
      aria-label={`${p.fileName}, ${t(`verdict.${p.decision}`)}${isBest ? `, ${t('compare.best')}` : ''}`}
      aria-current={isCurrent}
      className={cn(
        'focus-ring photo-well relative h-12 w-[68px] shrink-0 overflow-hidden rounded-md transition-opacity',
        isCurrent ? 'ring-2 ring-[#b87725] dark:ring-[#f0ca8e]' : 'opacity-70 hover:opacity-100',
      )}
    >
      {p.thumbUrl && <img src={p.thumbUrl} alt="" loading="lazy" decoding="async" className={cn('h-full w-full object-cover', p.decision === 'rejected' && 'opacity-50')} draggable={false} />}
      <span className="absolute left-1 top-1 rounded bg-black/55 px-1 text-[9px] font-semibold text-white tabular">{index + 1}</span>
      {isBest && (
        <span className="absolute right-1 top-1 flex size-4 items-center justify-center rounded-full bg-[#dfa24e] text-[#16110b]">
          <Award className="size-2.5" aria-hidden />
        </span>
      )}
      <span className="absolute bottom-1 left-1 flex rounded-full bg-black/55 p-[3px]">
        <DecisionDot decision={p.decision} user={p.mark.flag !== 'none'} pending={p.status !== 'analyzed'} size={6} />
      </span>
    </button>
  )
})

/**
 * Sliding window of the burst around the current frame (avoids mounting 80+
 * image nodes or subscribing to the entire photos map).
 */
export function GroupStrip({ ids, best, current }: { ids: string[]; best: string; current: string }) {
  const ref = useRef<HTMLDivElement>(null)
  const curIdx = Math.max(0, ids.indexOf(current))
  const half = Math.floor(GROUP_STRIP_WINDOW / 2)
  const start = Math.max(0, Math.min(ids.length - GROUP_STRIP_WINDOW, curIdx - half))
  const end = Math.min(ids.length, start + GROUP_STRIP_WINDOW)
  const windowed = ids.slice(start, end)

  useEffect(() => {
    const strip = ref.current
    const frame = strip?.querySelector<HTMLElement>(`[data-frame="${CSS.escape(current)}"]`)
    if (!strip || !frame) return
    const left = frame.offsetLeft - (strip.clientWidth - frame.offsetWidth) / 2
    strip.scrollLeft = Math.max(0, left)
  }, [current, start])

  return (
    <div ref={ref} className="relative flex items-center gap-1.5 overflow-x-auto px-0.5 pb-1.5 pt-0.5">
      {start > 0 && <span className="tabular shrink-0 px-1 text-[10px] text-default-400">+{formatNumber(start)}</span>}
      {windowed.map((id, offset) => (
        <GroupStripTile key={id} id={id} index={start + offset} isBest={id === best} isCurrent={id === current} />
      ))}
      {end < ids.length && <span className="tabular shrink-0 px-1 text-[10px] text-default-400">+{formatNumber(ids.length - end)}</span>}
    </div>
  )
}
