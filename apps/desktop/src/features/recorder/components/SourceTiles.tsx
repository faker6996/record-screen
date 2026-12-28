export type SourceKind = 'desktop' | 'window' | 'region'

export interface SourceTile {
  kind: SourceKind
  label: string
  detail: string
  disabled: boolean
}

interface SourceTilesProps {
  activeKind: SourceKind
  onSelect: (kind: SourceKind) => void
  tiles: SourceTile[]
}

/** A small screen with the part that will be recorded filled in. */
function SourceDiagram({ kind }: { kind: SourceKind }) {
  return (
    <svg
      aria-hidden="true"
      className="source-tiles__diagram"
      fill="none"
      height="50"
      viewBox="0 0 80 50"
      width="80"
    >
      <rect
        className={
          kind === 'desktop' ? 'source-tiles__captured' : 'source-tiles__screen'
        }
        height="48"
        rx="5"
        width="78"
        x="1"
        y="1"
      />
      {kind === 'desktop' ? (
        <path className="source-tiles__chrome" d="M9 41h62" />
      ) : (
        <path className="source-tiles__outline" d="M9 41h62" />
      )}
      {kind === 'window' ? (
        <>
          <rect
            className="source-tiles__captured"
            height="26"
            rx="3"
            width="42"
            x="19"
            y="9"
          />
          <path className="source-tiles__chrome" d="M24 14.5h9" />
        </>
      ) : null}
      {kind === 'region' ? (
        <>
          <rect
            className="source-tiles__captured source-tiles__captured--dashed"
            height="22"
            rx="1"
            width="36"
            x="28"
            y="11"
          />
        </>
      ) : null}
    </svg>
  )
}

export function SourceTiles({ activeKind, onSelect, tiles }: SourceTilesProps) {
  return (
    <div aria-label="What to record" className="source-tiles" role="group">
      {tiles.map((tile) => (
        <button
          aria-pressed={tile.kind === activeKind}
          className={`source-tiles__tile ${
            tile.kind === activeKind ? 'source-tiles__tile--active' : ''
          }`}
          data-testid={`recorder-source-${tile.kind}`}
          disabled={tile.disabled}
          key={tile.kind}
          onClick={() => {
            onSelect(tile.kind)
          }}
          type="button"
        >
          <SourceDiagram kind={tile.kind} />
          <span className="source-tiles__label">{tile.label}</span>
          <span className="source-tiles__detail">{tile.detail}</span>
        </button>
      ))}
    </div>
  )
}
