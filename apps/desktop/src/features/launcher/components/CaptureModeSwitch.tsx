import { Camera, Video } from 'lucide-react'
import { Segmented } from '../../../components/Segmented'

export type CaptureMode = 'record' | 'screenshot'

interface CaptureModeSwitchProps {
  mode: CaptureMode
  onChange: (mode: CaptureMode) => void
}

export function CaptureModeSwitch({ mode, onChange }: CaptureModeSwitchProps) {
  return (
    <Segmented
      ariaLabel="Capture mode"
      onChange={onChange}
      options={[
        {
          value: 'record',
          label: 'Record',
          icon: <Video aria-hidden="true" size={15} strokeWidth={1.9} />,
        },
        {
          value: 'screenshot',
          label: 'Screenshot',
          icon: <Camera aria-hidden="true" size={15} strokeWidth={1.9} />,
        },
      ]}
      value={mode}
    />
  )
}
