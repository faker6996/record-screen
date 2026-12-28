const TILE_WIDTH_CSS_PX = 256
const TILE_HEIGHT_CSS_PX = 64

/** An absolutely positioned rectangle that touches the page only when it changes. */
export class Patch {
  private readonly element: HTMLElement
  private placed: string | null = null

  constructor(parent: HTMLElement, className: string) {
    this.element = document.createElement('div')
    this.element.className = className
    this.element.hidden = true
    parent.append(this.element)
  }

  place(left: number, top: number, right: number, bottom: number) {
    const isVisible = right > left && bottom > top
    const next = isVisible ? `${left},${top},${right},${bottom}` : null
    if (next === this.placed) {
      return
    }
    this.placed = next
    this.element.hidden = !isVisible
    if (isVisible) {
      const { style } = this.element
      style.left = `${left}px`
      style.top = `${top}px`
      style.width = `${right - left}px`
      style.height = `${bottom - top}px`
    }
  }

  hide() {
    this.place(0, 0, 0, 0)
  }
}

interface Tile {
  left: number
  top: number
  right: number
  bottom: number
  /** The parts above, below, before and after the crop. */
  parts: Patch[]
}

/**
 * Shades the screen around a crop.
 *
 * What a pointer move costs is the area that has to be painted again. A canvas, four large panels
 * or a huge box shadow repaint most of the desktop each time, and on two monitors the crop trails
 * far behind the cursor. Of a shade cut into tiles only those under a moving edge change.
 */
export class CropShade {
  readonly width: number
  readonly height: number
  private readonly tiles: Tile[] = []

  constructor(root: HTMLElement, width: number, height: number) {
    this.width = width
    this.height = height
    const layer = document.createElement('div')
    layer.className = 'crop-shade'
    root.replaceChildren(layer)
    for (let top = 0; top < height; top += TILE_HEIGHT_CSS_PX) {
      for (let left = 0; left < width; left += TILE_WIDTH_CSS_PX) {
        this.tiles.push({
          left,
          top,
          right: Math.min(width, left + TILE_WIDTH_CSS_PX),
          bottom: Math.min(height, top + TILE_HEIGHT_CSS_PX),
          parts: Array.from({ length: 4 }, () => new Patch(layer, 'crop-shade__tile')),
        })
      }
    }
  }

  /** Leaves the given rectangle clear. An empty one shades the whole screen. */
  update(left: number, top: number, right: number, bottom: number) {
    for (const tile of this.tiles) {
      const [above, below, before, after] = tile.parts
      const middleTop = Math.max(tile.top, top)
      const middleBottom = Math.min(tile.bottom, bottom)
      above.place(tile.left, tile.top, tile.right, Math.min(tile.bottom, top))
      below.place(tile.left, Math.max(tile.top, bottom), tile.right, tile.bottom)
      before.place(tile.left, middleTop, Math.min(tile.right, left), middleBottom)
      after.place(Math.max(tile.left, right), middleTop, tile.right, middleBottom)
    }
  }
}
