import { Modal, ModalBody, ModalContent, ModalHeader } from '@heroui/react'
import { CircleCheck, Eye, EyeOff, ScanFace } from 'lucide-react'
import { useMemo, useState } from 'react'
import { IconBox } from '@/components/ui/IconBox'
import { cn } from '@/lib/cn'
import type { FaceView, NormRect, PhotoView } from '@/lib/contract'
import { formatNumber, formatPercent } from '@/lib/format'
import { useT } from '@/lib/i18n'
import { faceRegion } from './CloseUps'

function cropStyle(src: string, r: NormRect) {
  const px = r.w >= 1 ? 0 : (r.x / (1 - r.w)) * 100
  const py = r.h >= 1 ? 0 : (r.y / (1 - r.h)) * 100
  return {
    backgroundImage: `url("${src}")`,
    backgroundSize: `${100 / r.w}% ${100 / r.h}%`,
    backgroundPosition: `${px}% ${py}%`,
  }
}

export interface AuditedFace {
  index: number
  face: FaceView
  closed: boolean
  soft: boolean
  hasIssue: boolean
}

/** Sorts all detected faces so closed-eye and soft faces surface first for fast group-photo audits. */
export function sortFacesForAudit(faces: readonly FaceView[]): AuditedFace[] {
  return faces
    .map((face, index) => {
      const closed = face.eyesClosed === true
      const soft = face.sharpness !== null && face.sharpness < 0.45
      return { index, face, closed, soft, hasIssue: closed || soft }
    })
    .sort((a, b) => {
      if (a.closed !== b.closed) return a.closed ? -1 : 1
      if (a.soft !== b.soft) return a.soft ? -1 : 1
      return a.index - b.index
    })
}

/**
 * Group photo face audit modal: displays ALL detected faces (not capped at 6),
 * prioritising closed-eye and out-of-focus faces so users can verify wedding/family
 * group shots in seconds. Clicking any crop zooms straight to that face in the Loupe.
 */
export function FaceAuditModal({
  isOpen,
  onClose,
  photo,
  previewUrl,
  onFocusFace,
}: {
  isOpen: boolean
  onClose: () => void
  photo: PhotoView
  previewUrl: string | null
  onFocusFace: (face: FaceView) => void
}) {
  const t = useT()
  const [onlyIssues, setOnlyIssues] = useState(false)

  const audited = useMemo(() => sortFacesForAudit(photo.faces), [photo.faces])
  const closedCount = audited.filter((f) => f.closed).length
  const softCount = audited.filter((f) => f.soft).length
  const issueCount = audited.filter((f) => f.hasIssue).length
  const shown = onlyIssues && issueCount > 0 ? audited.filter((f) => f.hasIssue) : audited
  const aspect = photo.width && photo.height ? photo.width / photo.height : 1.5
  const src = previewUrl ?? photo.thumbUrl

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      size="4xl"
      scrollBehavior="inside"
      radius="lg"
      backdrop="blur"
      classNames={{ base: 'glass-strong rounded-[24px]', backdrop: 'bg-black/60' }}
    >
      <ModalContent>
        <ModalHeader className="flex flex-wrap items-center justify-between gap-3 pb-2 pt-5">
          <div className="flex items-center gap-3">
            <IconBox icon={ScanFace} size="sm" />
            <div>
              <h2 className="text-base font-semibold text-foreground">{t('selo.faceAudit.title')}</h2>
              <p className="text-xs font-normal text-default-400">
                {photo.fileName} ·{' '}
                {issueCount === 0
                  ? t('selo.faceAudit.allGood')
                  : t('selo.faceAudit.summary', {
                      total: formatNumber(audited.length),
                      closed: formatNumber(closedCount),
                      soft: formatNumber(softCount),
                    })}
              </p>
            </div>
          </div>

          {issueCount > 0 ? (
            <div className="inline-flex items-center rounded-full bg-white/[0.06] p-0.5 text-xs">
              <button
                type="button"
                aria-pressed={!onlyIssues}
                onClick={() => setOnlyIssues(false)}
                className={cn(
                  'rounded-full px-3 py-1 font-medium transition-colors',
                  !onlyIssues ? 'bg-white/15 text-white' : 'text-default-400 hover:text-foreground',
                )}
              >
                {t('selo.faceAudit.showAll')} ({formatNumber(audited.length)})
              </button>
              <button
                type="button"
                aria-pressed={onlyIssues}
                onClick={() => setOnlyIssues(true)}
                className={cn(
                  'rounded-full px-3 py-1 font-medium transition-colors',
                  onlyIssues ? 'bg-rose-500/80 text-white' : 'text-default-400 hover:text-foreground',
                )}
              >
                {t('selo.faceAudit.onlyIssues')} ({formatNumber(issueCount)})
              </button>
            </div>
          ) : (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-semibold text-emerald-300 ring-1 ring-emerald-400/30">
              <CircleCheck className="size-3.5" aria-hidden />
              {t('selo.faceAudit.allGood')}
            </span>
          )}
        </ModalHeader>

        <ModalBody className="pb-6">
          <p className="mb-2 text-xs text-default-400">{t('selo.faceAudit.clickToZoom')}</p>
          <ul className="grid grid-cols-3 gap-3 sm:grid-cols-4 md:grid-cols-5 lg:grid-cols-6">
            {shown.map((item) => (
              <li key={item.index}>
                <button
                  type="button"
                  onClick={() => {
                    onClose()
                    onFocusFace(item.face)
                  }}
                  className={cn(
                    'focus-ring group block w-full overflow-hidden rounded-xl text-left ring-1 transition-all duration-150 hover:-translate-y-0.5',
                    item.closed
                      ? 'ring-2 ring-rose-500/80'
                      : item.soft
                        ? 'ring-2 ring-amber-400/70'
                        : 'ring-white/10 hover:ring-white/30',
                  )}
                >
                  <div className="photo-well relative aspect-square bg-no-repeat" style={src ? cropStyle(src, faceRegion(item.face.bbox, aspect)) : undefined}>
                    <span className="absolute left-1.5 top-1.5 rounded-md bg-black/60 px-1.5 py-px text-[10px] font-semibold text-white/90 tabular">
                      #{item.index + 1}
                    </span>
                  </div>
                  <div className="space-y-1 bg-white/[0.04] px-2 py-1.5">
                    <div className="flex items-center justify-between gap-1">
                      <span
                        className={cn(
                          'inline-flex items-center gap-1 text-[11px] font-semibold',
                          item.closed ? 'text-rose-400' : item.face.eyesClosed === false ? 'text-emerald-400' : 'text-default-400',
                        )}
                      >
                        {item.closed ? <EyeOff className="size-3" aria-hidden /> : <Eye className="size-3" aria-hidden />}
                        {item.closed ? t('inspector.eyesClosed') : item.face.eyesClosed === false ? t('inspector.eyesOpen') : t('inspector.eyesUnknown')}
                      </span>
                    </div>
                    {item.face.sharpness !== null && (
                      <div className="flex items-center gap-1.5">
                        <span className="h-1 flex-1 overflow-hidden rounded-full bg-white/10">
                          <span
                            className={cn('block h-full rounded-full', item.soft ? 'bg-amber-400' : 'bg-emerald-400')}
                            style={{ width: `${Math.max(5, item.face.sharpness * 100)}%` }}
                          />
                        </span>
                        <span className={cn('tabular text-[10px]', item.soft ? 'text-amber-300' : 'text-default-400')}>
                          {formatPercent(item.face.sharpness)}
                        </span>
                      </div>
                    )}
                  </div>
                </button>
              </li>
            ))}
          </ul>
        </ModalBody>
      </ModalContent>
    </Modal>
  )
}
