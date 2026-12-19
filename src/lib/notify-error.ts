import { toCullError } from '@/lib/api/errors'
import { t } from '@/lib/i18n'
import { notify } from '@/lib/notify'

export function notifyError(error: unknown): void {
  notify({ title: t('errors.generic'), description: toCullError(error).message, tone: 'danger' })
}
