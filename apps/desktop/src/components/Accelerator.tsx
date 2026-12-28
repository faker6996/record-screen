import { Kbd } from './Kbd'

interface AcceleratorProps {
  accelerator: string
  platform: string
}

export function Accelerator({ accelerator, platform }: AcceleratorProps) {
  const primaryModifier = platform === 'macos' ? 'Cmd' : 'Ctrl'
  const keys = accelerator
    .split('+')
    .map((part) => part.replace('CmdOrCtrl', primaryModifier))

  return (
    <span aria-label={keys.join('+')} className="accelerator" role="img">
      {keys.map((key) => (
        <Kbd key={key}>{key}</Kbd>
      ))}
    </span>
  )
}
