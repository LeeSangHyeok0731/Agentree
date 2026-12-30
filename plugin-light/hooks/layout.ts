import type { Row, View } from '../types'

export type Line = {
  row: Row
  /** 가지 모양 */
  branch: string
  hasChildren: boolean
  /** 접어서 숨긴 줄 수 */
  hidden: number
}

/** 필터와 접기를 적용해 보일 줄만 남기고 가지를 붙인다. */
export function layout(rows: Row[], { all, folded }: View): Line[] {
  const shown = all ? rows : rows.filter(row => row.active)
  const lines: Line[] = []
  // 깊이마다 이어질 형제가 있는지
  const open: boolean[] = []
  for (let i = 0; i < shown.length; i++) {
    const row = shown[i]!
    let end = i + 1
    while (end < shown.length && shown[end]!.depth > row.depth) end++
    const hasNext = shown[end]?.depth === row.depth
    open.length = row.depth
    let branch = ''
    if (row.depth > 0) {
      for (let d = 1; d < row.depth; d++) branch += open[d] ? '│  ' : '   '
      branch += hasNext ? '├─ ' : '└─ '
    }
    open[row.depth] = hasNext
    const inside = end - i - 1
    const isFolded = inside > 0 && folded.includes(row.id)
    lines.push({ row, branch, hasChildren: inside > 0, hidden: isFolded ? inside : 0 })
    if (isFolded) i = end - 1
  }
  return lines
}

// 한글, 한자, 가나, 전각 기호와 그림 문자는 터미널에서 두 칸이다
const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6]|\p{Emoji_Presentation}/u

export function width(text: string): number {
  let cells = 0
  for (const c of text) cells += WIDE.test(c) ? 2 : 1
  return cells
}

/** `room`칸에 들도록 자르고 남는 칸은 채운다. */
export function fit(text: string, room: number): string {
  if (room <= 0) return ''
  const total = width(text)
  if (total <= room) return text + ' '.repeat(room - total)
  let cut = ''
  let cells = 0
  for (const c of text) {
    const w = width(c)
    if (cells + w > room - 1) break
    cut += c
    cells += w
  }
  return `${cut}…${' '.repeat(room - 1 - cells)}`
}
