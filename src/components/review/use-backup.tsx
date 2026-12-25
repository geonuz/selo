import { useState, type ReactNode } from 'react'
import { ConfirmDialog } from '@/components/ui/ConfirmDialog'
import { api } from '@/lib/api'
import { toCullError } from '@/lib/api/errors'
import type { BackupInfo } from '@/lib/contract'
import { formatSavedAt } from '@/lib/format'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'
import { notifyError } from '@/lib/notify-error'
import { useReviewStore } from '@/store/review-store'

function report(error: unknown): void {
  const { code } = toCullError(error)
  if (code === 'badBackup') notify({ title: t('backup.bad'), tone: 'danger' })
  else if (code === 'alreadyRunning') notify({ title: t('backup.analysing'), tone: 'warning' })
  else notifyError(error)
}

/** Saves the choices of the open project in a file, and brings them back from one. */
export function useBackup(): { save: () => Promise<void>; pick: () => Promise<void>; dialog: ReactNode } {
  const [found, setFound] = useState<{ projectId: string; backup: BackupInfo } | null>(null)

  const save = async () => {
    const projectId = useReviewStore.getState().projectId
    if (!projectId) return
    try {
      const saved = await api().saveBackup(projectId)
      if (!saved) return
      notify({
        title: t('backup.saved', { count: saved.photos }),
        tone: 'success',
        action: { label: t('backup.show'), run: () => void api().revealInFolder(saved.path) },
        timeout: 8000,
      })
    } catch (error) {
      report(error)
    }
  }

  const pick = async () => {
    const projectId = useReviewStore.getState().projectId
    if (!projectId) return
    try {
      const backup = await api().pickBackup(projectId)
      if (!backup) return
      if (backup.photos > 0 && backup.missing === backup.photos) notify({ title: t('backup.otherShoot'), description: backup.name, tone: 'warning' })
      else setFound({ projectId, backup })
    } catch (error) {
      report(error)
    }
  }

  const restore = async ({ projectId, backup }: { projectId: string; backup: BackupInfo }) => {
    try {
      await api().restoreBackup(projectId, backup.path)
      const data = await api().getProject(projectId)
      if (useReviewStore.getState().projectId !== projectId) return
      useReviewStore.getState().load(data)
      notify({ title: t('backup.restored', { count: backup.photos - backup.missing }), tone: 'success' })
    } catch (error) {
      report(error)
    }
  }

  const backup = found?.backup
  const dialog = (
    <ConfirmDialog
      open={found !== null}
      title={t('backup.confirmTitle')}
      body={
        backup
          ? `${t('backup.confirmBody', { name: backup.name, date: formatSavedAt(backup.savedAt), count: backup.photos })}${backup.missing > 0 ? ` ${t('backup.missing', { count: backup.missing })}` : ''}`
          : ''
      }
      confirmLabel={t('backup.confirm')}
      onConfirm={() => found && void restore(found)}
      onClose={() => setFound(null)}
    />
  )
  return { save, pick, dialog }
}
