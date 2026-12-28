import type { ReactNode } from 'react'

interface SegmentedProps<T extends string> {
  ariaLabel: string
  onChange: (value: T) => void
  options: Array<{ value: T; label: string; icon?: ReactNode }>
  value: T
}

export function Segmented<T extends string>({
  ariaLabel,
  onChange,
  options,
  value,
}: SegmentedProps<T>) {
  return (
    <div aria-label={ariaLabel} className="segmented" role="group">
      {options.map((option) => (
        <button
          aria-pressed={option.value === value}
          className={`segmented__option ${
            option.value === value ? 'segmented__option--active' : ''
          }`}
          key={option.value}
          onClick={() => {
            onChange(option.value)
          }}
          type="button"
        >
          {option.icon}
          {option.label}
        </button>
      ))}
    </div>
  )
}
