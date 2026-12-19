import { useCallback, useEffect, useRef, useState } from 'react'
import { cn } from '@/lib/cn'
import type { PhotoView } from '@/lib/contract'
import { useT } from '@/lib/i18n'
import { appendRetouchPreset, RETOUCH_NOTE_PRESET_KEYS } from '@/lib/retouch'
import { useReviewStore } from '@/store/review-store'

/**
 * Per-photo retouching note with quick preset chips.
 * Saves on blur, preset click, or ⌘/Ctrl+Enter.
 */
export function RetouchNoteEditor({ photo }: { photo: PhotoView }) {
  const t = useT()
  const mark = useReviewStore((s) => s.mark)
  const [draft, setDraft] = useState(photo.mark.retouchNote)
  const pendingRef = useRef({ photoId: photo.id, draft: photo.mark.retouchNote, saved: photo.mark.retouchNote })

  const flush = useCallback(
    (photoId: string, value: string, saved: string) => {
      const trimmed = value.trim()
      if (trimmed === saved.trim()) return
      pendingRef.current.saved = trimmed
      void mark({ retouchNote: trimmed }, { ids: [photoId], advance: false })
    },
    [mark],
  )

  useEffect(() => {
    const prev = pendingRef.current
    if (prev.photoId !== photo.id) {
      flush(prev.photoId, prev.draft, prev.saved)
    }
    pendingRef.current = { photoId: photo.id, draft: photo.mark.retouchNote, saved: photo.mark.retouchNote }
    setDraft(photo.mark.retouchNote)
  }, [photo.id, photo.mark.retouchNote, flush])

  useEffect(() => {
    return () => {
      const prev = pendingRef.current
      flush(prev.photoId, prev.draft, prev.saved)
    }
  }, [flush])

  const commit = (value: string) => {
    flush(photo.id, value, pendingRef.current.saved)
  }

  const updateDraft = (value: string) => {
    pendingRef.current.draft = value
    setDraft(value)
  }

  const addPreset = (phrase: string) => {
    const next = appendRetouchPreset(draft, phrase)
    updateDraft(next)
    commit(next)
  }

  return (
    <div className="space-y-2.5">
      <textarea
        rows={2}
        value={draft}
        onChange={(e) => updateDraft(e.target.value)}
        onBlur={() => commit(draft)}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
            e.preventDefault()
            commit(draft)
            e.currentTarget.blur()
          }
        }}
        placeholder={t('selo.retouch.notePlaceholder')}
        className="focus-ring w-full resize-none rounded-xl bg-default-100/80 px-3 py-2 text-xs leading-relaxed text-foreground placeholder:text-default-400 dark:bg-white/[0.05]"
      />
      <div className="flex flex-wrap gap-1">
        {RETOUCH_NOTE_PRESET_KEYS.map((key) => {
          const phrase = t(`selo.retouch.presets.${key}`)
          const active = draft.includes(phrase)
          return (
            <button
              key={key}
              type="button"
              onClick={() => addPreset(phrase)}
              className={cn(
                'focus-ring rounded-full px-2 py-0.5 text-[11px] transition-colors',
                active
                  ? 'bg-[#dfa24e]/22 text-[#f5d7a3] ring-1 ring-[#dfa24e]/45'
                  : 'bg-default-100 text-default-600 hover:bg-default-200 dark:bg-white/[0.05] dark:text-default-400 dark:hover:bg-white/[0.1] dark:hover:text-foreground',
              )}
            >
              + {phrase}
            </button>
          )
        })}
      </div>
    </div>
  )
}
