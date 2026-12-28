import {
  AlertCircle,
  CheckCircle2,
  RefreshCw,
  ShieldAlert,
} from 'lucide-react'
import type { PermissionCheck } from '../../../types/desktop'

interface PermissionsPanelProps {
  permissions: PermissionCheck[]
  onOpenPermissionSettings: (permissionName: string) => Promise<void>
  onRefreshPermissions: () => Promise<void>
  onRequestPermission: (permissionName: string) => Promise<void>
}

const STATUS_LABELS: Record<PermissionCheck['status'], string> = {
  granted: 'Granted',
  pending: 'Needs access',
  unsupported: 'Not supported',
}

function actionLabel(permissionName: string) {
  switch (permissionName) {
    case 'Screen recording':
      return 'Request access'
    case 'Microphone':
      return 'Request access'
    default:
      return 'Refresh'
  }
}

export function PermissionsPanel({
  onOpenPermissionSettings,
  onRefreshPermissions,
  onRequestPermission,
  permissions,
}: PermissionsPanelProps) {
  const pendingCount = permissions.filter(
    (permission) => permission.status === 'pending',
  ).length
  const grantedCount = permissions.filter(
    (permission) => permission.status === 'granted',
  ).length

  return (
    <section className="permissions-panel">
      <div className="permissions-panel__summary">
        <p>
          <strong>
            {pendingCount > 0
              ? 'Setup needed'
              : grantedCount === permissions.length
                ? 'Everything is ready'
                : 'No action needed'}
          </strong>
          <span>
            {grantedCount} of {permissions.length} granted
          </span>
        </p>
        <button
          className="button button--ghost button--small"
          onClick={() => void onRefreshPermissions()}
          type="button"
        >
          <RefreshCw aria-hidden="true" size={15} strokeWidth={1.9} />
          Refresh
        </button>
      </div>

      <div className="row-list">
        {permissions.map((permission) => (
          <article className="row permissions-panel__item" key={permission.name}>
            <span
              aria-hidden="true"
              className={`permissions-panel__icon permissions-panel__icon--${permission.status}`}
            >
              {permission.status === 'granted' ? (
                <CheckCircle2 size={19} strokeWidth={1.9} />
              ) : permission.status === 'pending' ? (
                <AlertCircle size={19} strokeWidth={1.9} />
              ) : (
                <ShieldAlert size={19} strokeWidth={1.9} />
              )}
            </span>
            <div className="row__copy row__copy--wide">
              <strong>{permission.name}</strong>
              <p className="row__note">{permission.guidance}</p>
              {permission.status === 'pending' ? (
                <div className="permissions-panel__actions">
                  <button
                    className="button button--emphasis button--small"
                    onClick={() => void onRequestPermission(permission.name)}
                    type="button"
                  >
                    {actionLabel(permission.name)}
                  </button>
                  <button
                    className="button button--secondary button--small"
                    onClick={() => void onOpenPermissionSettings(permission.name)}
                    type="button"
                  >
                    Open system settings
                  </button>
                </div>
              ) : null}
            </div>
            <span
              className={`permissions-panel__status permissions-panel__status--${permission.status}`}
            >
              {STATUS_LABELS[permission.status]}
            </span>
          </article>
        ))}
      </div>
    </section>
  )
}
