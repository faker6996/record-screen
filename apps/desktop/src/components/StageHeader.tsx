import type { ReactNode } from 'react'

interface StageHeaderProps {
  aside?: ReactNode
  badge?: ReactNode
  description: string
  title: string
}

/** The one title block of a launcher page. Panels never render a second one. */
export function StageHeader({ aside, badge, description, title }: StageHeaderProps) {
  return (
    <header className="stage-header">
      <div className="stage-header__copy">
        <div className="stage-header__title-row">
          <h1 className="stage-header__title">{title}</h1>
          {badge}
        </div>
        <p className="stage-header__description">{description}</p>
      </div>
      {aside}
    </header>
  )
}
