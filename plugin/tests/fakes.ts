import type { test } from 'claude-code/testing'

export type On = Parameters<Extract<Parameters<typeof test>[1], (...args: never[]) => unknown>>[1]

/** 끝까지 돌고 이렇게 출력한 명령 */
export const ran = (stdout: string) => ({
  value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
})

/** agentree가 표준 출력에 쓴 글자 */
export const wrote = (text: string) => ({ value: { stream: 'stdout' as const, text } })

/** agentree가 보낸 메시지 한 줄 */
export const sent = (message: object) => wrote(`${JSON.stringify(message)}\n`)

/** 글자 하나로 된 화면 */
export const screen = (text: string) => sent({ lines: [[{ t: text }]] })

/** 더 보내는 것 없이 켜져 있는 agentree */
export const silence = () => new Promise<never>(() => {})

type Options = {
  env?: Record<string, string>
  /** `/agentree`를 칠 때 패널이 이미 놓여 있는지 */
  isPlaced?: () => boolean
}

/** 패널을 열 수 있는 Claude Code. agentree에 보낸 줄을 모은다. */
export function fakeClaude(on: On, { env = {}, isPlaced = () => false }: Options = {}) {
  const received: string[] = []
  on('ui.panes', () => ({
    value: isPlaced() ? [{ id: 'agentree', title: 'Agentree', isPlaced: true, isShown: true, isFocused: true }] : [],
  }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('env.get', (_, e) => ({ value: env[e.name] }))
  on('process.send', (_, e) => {
    if ('text' in e) received.push(e.text)
    return { value: undefined }
  })
  return received
}

/** 따로 도는 반복문이 그릴 때까지 다시 그려 보며 찾는다. */
export async function waitFor<T>(ui: { redraw(): Promise<unknown> }, find: () => Promise<T | undefined>) {
  for (let i = 0; i < 50; i++) {
    await ui.redraw()
    const found = await find()
    if (found) return found
  }
  return undefined
}
