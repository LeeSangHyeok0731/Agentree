import type { Child, EngineInterface } from 'claude-code'

import type { Message } from '../types'

let child: Child | undefined
// 넘기는 순서를 지킨다
let sending: Promise<void> = Promise.resolve()

/** 켜 둔 `agentree --embed`가 있는지 */
export function isRunning(): boolean {
  return child !== undefined
}

/** 그 사이 끄거나 새로 띄우지 않았는지 */
export function isCurrent(token: Child): boolean {
  return child === token
}

export async function launch($: EngineInterface, bin: string): Promise<Child> {
  const { token } = await $.process.open({ argv: [bin, '--embed'] })
  child = token
  return token
}

export async function stop($: EngineInterface) {
  const token = child
  child = undefined
  if (token) await $.process.close({ token }).catch(() => {})
}

/** 크기나 키를 한 줄씩 보낸다. 켜 둔 것이 없으면 버린다. */
export function send($: EngineInterface, messages: object[]) {
  const token = child
  if (!token || messages.length === 0) return
  const text = messages.map(m => `${JSON.stringify(m)}\n`).join('')
  // 막 끝난 agentree에 보내다 실패한 것은 receive를 부른 쪽이 처리한다
  sending = sending.then(() => $.process.send({ token, text })).catch(() => {})
}

/** 끝날 때까지 한 번에 온 메시지를 묶어 넘긴다. 읽다가 실패하면 code가 null이고 아직 살아 있을 수 있다. */
export async function receive(
  $: EngineInterface,
  token: Child,
  take: (messages: Message[]) => Promise<void>,
): Promise<{ code: number | null; errors: string }> {
  let rest = ''
  let errors = ''
  try {
    for (;;) {
      const piece = await $.process.read({ token })
      if ('exit' in piece) return { code: piece.exit.code, errors }
      if (!('text' in piece)) continue
      if (piece.stream === 'stderr') {
        errors = (errors + piece.text).slice(-500)
        continue
      }
      const lines = (rest + piece.text).split('\n')
      rest = lines.pop() ?? ''
      await take(lines.filter(Boolean).map(line => JSON.parse(line)))
    }
  } catch (e) {
    return { code: null, errors: errors || String(e) }
  }
}
