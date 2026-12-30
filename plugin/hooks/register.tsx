import { atom, read, update } from 'claude-code'
import type { Child, EngineInterface, Register } from 'claude-code'

import type { Post, View } from '../types'

const PANE = 'agentree'
const DOWNLOAD = 'https://github.com/LeeSangHyeok0731/Agentree/releases'
/** 이 플러그인이 아는 `--embed` 형식의 버전 */
const PROTOCOL = 'embed 1'
const EMPTY: View = { lines: [] }

const view = atom({ plugin: 'agentree', key: 'view' } as const, EMPTY, { shape: 'view-1' })

let child: Child | undefined
let size: { cols: number; rows: number } | undefined
/** 패널이 열려 있다. 띄우는 사이에 닫혔으면 agentree를 켜지 않는다. */
let isOpen = false
/** 창 전체로 열려 있다 */
let isFull = false
// 화면이 겹쳐 보낸 키 중 이미 넘긴 것을 거른다
let screen = ''
let handled = 0
// 넘기는 순서를 지킨다
let sending: Promise<void> = Promise.resolve()

async function show($: EngineInterface, next: View) {
  await update($, view, () => next)
}

/** 이 컴퓨터의 agentree. 개발 중에는 AGENTREE_BIN으로 바꾼다. */
async function program($: EngineInterface) {
  return (await $.env.get('AGENTREE_BIN')) || 'agentree'
}

/** 띄울 수 없으면 그 이유. 이전 버전에 바로 --embed를 주면 터미널에 TUI를 그려 버리므로 먼저 묻는다. */
async function problem($: EngineInterface, bin: string): Promise<string | undefined> {
  try {
    const { stdout } = await $.process.run([bin, '--embed', '--version'])
    if (stdout.trim().endsWith(PROTOCOL)) return undefined
    return `설치된 버전(${stdout.trim()})과 플러그인이 맞지 않습니다. 둘 다 최신으로 업데이트해 주세요: ${DOWNLOAD}`
  } catch {
    return `agentree 명령을 찾지 못했습니다. 설치한 뒤 Claude Code를 다시 켜 주세요: ${DOWNLOAD}`
  }
}

function send($: EngineInterface, messages: object[]) {
  const token = child
  if (!token || messages.length === 0) return
  const text = messages.map(m => `${JSON.stringify(m)}\n`).join('')
  // 막 끝난 agentree에 보내다 실패한 것은 follow가 처리한다
  sending = sending.then(() => $.process.send({ token, text })).catch(() => {})
}

/** agentree가 끝날 때까지 보내는 화면을 받아 그린다. */
async function follow($: EngineInterface, token: Child) {
  let rest = ''
  let errors = ''
  let code: number | null = null
  let restart = false
  try {
    for (;;) {
      const piece = await $.process.read({ token })
      if ('exit' in piece) {
        code = piece.exit.code
        break
      }
      if (!('text' in piece)) continue
      if (piece.stream === 'stderr') {
        errors = (errors + piece.text).slice(-500)
        continue
      }
      const lines = (rest + piece.text).split('\n')
      rest = lines.pop() ?? ''
      const messages = lines.filter(Boolean).map(line => JSON.parse(line))
      if (messages.some(m => m.restart)) restart = true
      if (messages.some(m => m.bell)) $.ui.toast('입력을 기다리는 세션이 있습니다')
      // 밀린 화면은 건너뛰고 마지막 것만 그린다
      const last = messages.filter(m => m.lines).pop()
      if (last) await show($, { lines: last.lines })
    }
  } catch (e) {
    errors ||= String(e)
  }
  // 패널을 닫아서 끝난 것이면 할 일이 없다
  if (child !== token) return
  child = undefined
  // 업데이트했으면 새 버전을 띄운다. 첫 화면이 올 때까지 업데이트 중이라는 화면을 그대로 둔다.
  if (code === 0 && restart) await start($)
  else if (code === 0) await $.ui.close({ id: PANE })
  else await show($, { lines: [], notice: `agentree가 멈췄습니다. ${errors.trim()}` })
}

async function start($: EngineInterface) {
  if (child) return
  const bin = await program($)
  const notice = await problem($, bin)
  if (notice) {
    await show($, { lines: [], notice })
    return
  }
  if (!isOpen) return
  const { token } = await $.process.open({ argv: [bin, '--embed'] })
  child = token
  if (size) send($, [size])
  void follow($, token)
}

async function stop($: EngineInterface) {
  const token = child
  child = undefined
  if (token) await $.process.close({ token }).catch(() => {})
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: 'agentree',
      description: '세션과 서브에이전트 트리를 옆에 띄우거나 닫습니다 (full: 전체 화면)',
    })
    return next(e)
  })

  on('command.run', { command: 'agentree' }, async ($, e) => {
    const isFull = e.args.trim() === 'full'
    const panes = await $.ui.panes()
    if (!isFull && panes.some(p => p.id === PANE && p.isPlaced)) {
      await $.ui.close({ id: PANE })
      return {}
    }
    isOpen = true
    await $.ui.open({
      id: PANE,
      title: 'Agentree',
      focus: true,
      rows: 24,
      columns: 100,
      ...(isFull ? { placement: 'full' as const } : {}),
    })
    if (!child) await show($, EMPTY)
    await start($)
    return {}
  })

  on('ui.close', { id: PANE }, async ($, e, next) => {
    const closed = await next(e)
    isOpen = false
    await stop($)
    return closed
  })

  on('ui.message', { requestId: PANE, element: 'screen' }, async ($, e, next) => {
    const post = e.data as Post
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
    send($, messages)
    return next(e)
  })

  // 패널이 키보드를 가진 동안의 키. 전체 화면에서는 오지 않고 screen.tsx가 받는다.
  // Esc는 프롬프트로 돌아가는 키로 남긴다.
  on('ui.key', { component: 'Pane', requestId: PANE }, ($, e, next) => {
    if (!child || e.key === 'escape') return next(e)
    const { key, ctrl, shift, meta } = e
    send($, [{ key, ctrl, shift, meta }])
    return {}
  })

  // 창 전체로 열면 Tab은 키로 오지 않고 초점을 닫기 단추로 옮긴다. 그 자리에 두고 Tab으로 넘긴다.
  on('ui.focus', { component: 'Pane', requestId: PANE }, ($, e, next) => {
    if (!isFull || !child || e.element !== undefined) return next(e)
    send($, [{ key: 'tab' }])
    return { deny: 'Tab은 agentree가 쓴다' }
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) => {
    const { lines, notice } = await read($, view)
    if (e.surface !== 'terminal' && e.surface !== 'desktop') {
      const { Text } = $.ui.resolve(e)
      return <Text>터미널에서 열어 주세요.</Text>
    }
    isFull = e.props.placement === 'full'
    const { Box, Client, Text } = $.ui.resolve(e)
    if (notice) return <Text>{notice}</Text>
    return (
      <Box width={e.props.bodyColumns} height={e.props.scroll.bodyRows}>
        <Client
          key="screen"
          module="./screen.tsx"
          props={{ lines }}
          width="100%"
          height="100%"
          autoFocus
        />
      </Box>
    )
  })
}
