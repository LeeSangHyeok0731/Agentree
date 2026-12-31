import type { Post, Size } from '../types'

let size: Size | undefined
// 화면이 겹쳐 보낸 키 중 이미 넘긴 것을 거른다
let screen = ''
let handled = 0

/** 화면이 마지막으로 알린 크기. 새로 띄운 agentree에 먼저 알려 준다. */
export function lastSize(): Size | undefined {
  return size
}

/** 화면이 보낸 것 중 agentree에 아직 넘기지 않은 크기와 키. */
export function unsent(post: Post): object[] {
  if (post.id !== screen) {
    screen = post.id
    handled = 0
  }
  const messages: object[] = []
  if (post.cols !== size?.cols || post.rows !== size?.rows) {
    size = { cols: post.cols, rows: post.rows }
    messages.push(size)
  }
  for (const { n, ...key } of post.keys) {
    if (n <= handled) continue
    handled = n
    messages.push(key)
  }
  return messages
}
