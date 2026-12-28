interface SwitchProps {
  checked: boolean
  disabled?: boolean
  id?: string
  label: string
  onChange: (checked: boolean) => void
  testId?: string
}

export function Switch({
  checked,
  disabled = false,
  id,
  label,
  onChange,
  testId,
}: SwitchProps) {
  return (
    <button
      aria-label={label}
      aria-pressed={checked}
      className={`switch ${checked ? 'switch--on' : ''}`}
      data-testid={testId}
      disabled={disabled}
      id={id}
      onClick={() => {
        onChange(!checked)
      }}
      type="button"
    >
      <span className="switch__thumb" />
    </button>
  )
}
