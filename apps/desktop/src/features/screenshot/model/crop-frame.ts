import { CropShade, Patch } from '../../../components/crop-shade'
import type { Rect } from './types'

const EDGE_CSS_PX = 2
const EDGE_COUNT = 4
const HANDLE_COUNT = 8
const HANDLE_RADIUS_CSS_PX = 5.5

/** The shade around the crop, its border and its handles. */
export class CropFrame {
  private readonly shade: CropShade
  private readonly edges: Patch[]
  private readonly handles: Patch[]

  constructor(root: HTMLElement, width: number, height: number) {
    this.shade = new CropShade(root, width, height)
    this.edges = Array.from(
      { length: EDGE_COUNT },
      () => new Patch(root, 'screenshot__edge'),
    )
    this.handles = Array.from(
      { length: HANDLE_COUNT },
      () => new Patch(root, 'screenshot__handle'),
    )
  }

  covers(width: number, height: number) {
    return this.shade.width === width && this.shade.height === height
  }

  /** Shades everything outside `crop`, or the whole screen without one. */
  update(crop: Rect | null) {
    const left = crop?.x ?? this.shade.width
    const top = crop?.y ?? this.shade.height
    const right = left + (crop?.width ?? 0)
    const bottom = top + (crop?.height ?? 0)
    this.shade.update(left, top, right, bottom)

    if (!crop) {
      for (const patch of [...this.edges, ...this.handles]) {
        patch.hide()
      }
      return
    }

    const [topEdge, bottomEdge, leftEdge, rightEdge] = this.edges
    topEdge.place(left, top, right, top + EDGE_CSS_PX)
    bottomEdge.place(left, bottom - EDGE_CSS_PX, right, bottom)
    leftEdge.place(left, top, left + EDGE_CSS_PX, bottom)
    rightEdge.place(right - EDGE_CSS_PX, top, right, bottom)

    const centerX = (left + right) / 2
    const centerY = (top + bottom) / 2
    const anchors = [
      [left, top],
      [centerX, top],
      [right, top],
      [right, centerY],
      [right, bottom],
      [centerX, bottom],
      [left, bottom],
      [left, centerY],
    ]
    anchors.forEach(([x, y], index) => {
      this.handles[index].place(
        x - HANDLE_RADIUS_CSS_PX,
        y - HANDLE_RADIUS_CSS_PX,
        x + HANDLE_RADIUS_CSS_PX,
        y + HANDLE_RADIUS_CSS_PX,
      )
    })
  }
}
