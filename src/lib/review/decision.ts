import type { DecisionCounts, FinalDecision, PhotoView, ProjectSummary, UserMark, Verdict } from '@/lib/contract'
import type { Translate } from '@/lib/i18n'

/** Mirror of `cull_types::final_decision`: the photographer's flag wins. */
export function finalDecision(verdict: Verdict | null | undefined, mark: UserMark): FinalDecision {
  if (mark.flag === 'pick') return 'selected'
  if (mark.flag === 'alternative') return 'alternative'
  if (mark.flag === 'review') return 'toReview'
  if (mark.flag === 'reject') return 'rejected'
  if (verdict === 'keep') return 'selected'
  if (verdict === 'alternate') return 'alternative'
  if (verdict === 'reject') return 'rejected'
  return 'toReview'
}

/**
 * Computes the next user `Flag` when toggling a photo into or out of a target category.
 * Clicking an already-active category moves the photo out of it (restoring AI verdict when
 * different, or stepping down to a sensible neighbouring bucket so the toggle always reacts).
 */
export function toggledFlagForDecision(
  photo: PhotoView,
  target: FinalDecision,
): 'none' | 'pick' | 'alternative' | 'review' | 'reject' {
  const ai = photo.assessment?.verdict
  const active = photo.decision === target
  if (!active) {
    return target === 'selected'
      ? 'pick'
      : target === 'alternative'
        ? 'alternative'
        : target === 'toReview'
          ? 'review'
          : 'reject'
  }
  // Already in `target`: toggle out.
  if (target === 'selected') {
    return ai === 'keep' ? 'alternative' : 'none'
  }
  if (target === 'alternative') {
    return ai === 'alternate' ? 'review' : 'none'
  }
  if (target === 'toReview') {
    return ai === 'maybe' || !ai ? 'alternative' : 'none'
  }
  return ai === 'reject' ? 'review' : 'none'
}

export function applyMarkPatch(photo: PhotoView, patch: Partial<UserMark>): PhotoView {
  const nextStage = patch.flag === 'reject' && patch.stage === undefined ? 'none' : (patch.stage ?? photo.mark.stage)
  const mark: UserMark = { ...photo.mark, ...patch, stage: nextStage }
  return { ...photo, mark, decision: finalDecision(photo.assessment?.verdict, mark) }
}

export function countDecisions(photos: Iterable<PhotoView>): DecisionCounts {
  const counts: DecisionCounts = { selected: 0, alternative: 0, toReview: 0, rejected: 0 }
  for (const p of photos) counts[p.decision] += 1
  return counts
}

export const EMPTY_MARK: UserMark = {
  flag: 'none',
  rating: 0,
  label: 'none',
  stage: 'none',
  retouchNote: '',
  voteA: 'none',
  voteB: 'none',
}

export interface MarkChange {
  ids: string[]
  patch: Partial<UserMark>
}

/**
 * "Choose this one" (S, and the compare view's Choose): keeps `winner` and
 * rejects what competes with it. `seen` are the photos shown next to it (a
 * compare page): all of them are rejected. Of `pool` (the rest of its burst,
 * or of the comparison), only the photos selected right now are rejected, by
 * the AI or by the photographer: to-review photos nobody looked at don't move.
 * One list of changes, so one undo puts everything back.
 */
export function chooseChanges(photos: Readonly<Record<string, PhotoView>>, winner: string, { seen = [], pool = [] }: { seen?: readonly string[]; pool?: readonly string[] }): MarkChange[] {
  const rejected = new Set<string>()
  const consider = (id: string, always: boolean) => {
    const p = photos[id]
    if (!p || id === winner || p.mark.flag === 'reject') return
    if (always || p.decision === 'selected') rejected.add(id)
  }
  seen.forEach((id) => consider(id, true))
  pool.forEach((id) => consider(id, false))
  const changes: MarkChange[] = [{ ids: [winner], patch: { flag: 'pick' } }]
  if (rejected.size) changes.push({ ids: [...rejected], patch: { flag: 'reject' } })
  return changes
}

/** Resolves reviewer A & B display names using custom names or localized defaults. */
export function resolveReviewerNames(
  project: Pick<ProjectSummary, 'reviewerA' | 'reviewerB'> | null,
  t: Translate,
): { a: string; b: string } {
  return {
    a: project?.reviewerA?.trim() || t('selo.joint.defaults.generalA'),
    b: project?.reviewerB?.trim() || t('selo.joint.defaults.generalB'),
  }
}
