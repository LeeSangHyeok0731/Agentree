import { atom, read, update } from 'claude-code'
import type { Child, EngineInterface, Register } from 'claude-code'

import type { Folded, Post, View } from '../types'
import { install, installedPath } from './install'
import { texts } from './texts'

const PANE = 'agentree'
/** 이 플러그인이 아는 `--embed` 형식의 버전 */
const PROTOCOL = 'embed 1'
const EMPTY: View = { lines: [] }

const view = atom({ plugin: 'agentree', key: 'view' } as const, EMPTY, { shape: 'view-1' })

const folded = atom({ plugin: 'agentree', key: 'folded' } as const, null)

let child: Child | undefined
let size: { cols: number; rows: number } | undefined
/** 패널이 열려 있거나 접혀 있다. 띄우는 사이에 닫혔으면 agentree를 켜지 않는다. */
let isOpen = false
/** 접느라 패널을 닫는 중이다. agentree는 끄지 않는다. */
let isFolding = false
/** agentree를 찾아 띄우는 중이다. 겹쳐 불러도 하나만 띄운다. */
let isStarting = false
/** 설치하는 중이다. 패널을 닫아도 설치는 계속된다. */
let isInstalling = false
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

/** `--embed`에 답하는 형식의 버전. 없는 파일이면 undefined. 이전 버전에 바로 --embed를 주면 터미널에 TUI를 그려 버리므로 먼저 묻는다. */
async function version($: EngineInterface, bin: string): Promise<string | undefined> {
  const asked = await $.process.run([bin, '--embed', '--version']).catch(() => undefined)
  return asked?.stdout.trim()
}

/** 띄울 수 있는 agentree. 없으면 이유를 보여주고 undefined. 개발 중에는 AGENTREE_BIN만 본다. */
async function program($: EngineInterface): Promise<string | undefined> {
  const t = await texts($)
  const custom = await $.env.get('AGENTREE_BIN')
  const installed = custom ? undefined : await installedPath($)
  let mismatch: string | undefined
  // 막 설치했으면 켜져 있던 Claude Code의 PATH에는 아직 없다
  for (const bin of custom ? [custom] : ['agentree', installed]) {
    const found = bin && (await version($, bin))
    if (!bin || !found) continue
    if (found.endsWith(PROTOCOL)) return bin
    mismatch ??= found
  }
  if (mismatch) {
    await show($, { lines: [], notice: t.mismatch(mismatch) })
    return undefined
  }
  await show($, installed ? { lines: [], notice: t.offer, button: t.install } : { lines: [], notice: t.missing })
  return undefined
}

/** 패널의 설치 단추. 끝나면 그 자리에서 연다. */
async function setUp($: EngineInterface) {
  if (isInstalling) return
  isInstalling = true
  const t = await texts($)
  try {
    await show($, { lines: [], notice: t.installing })
    await install($)
  } catch (e) {
    const reason = e instanceof Error ? e.message : String(e)
    await show($, { lines: [], notice: t.failed(reason), button: t.retry })
    return
  } finally {
    isInstalling = false
  }
  await start($)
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
      if (messages.some(m => m.bell)) $.ui.toast((await texts($)).waiting)
      // 밀린 화면은 건너뛰고 마지막 것만 그린다
      const last = messages.filter(m => m.lines).pop()
      if (last) await show($, { lines: last.lines })
    }
  } catch (e) {
    errors ||= String(e)
  }
  // 패널을 닫아서 끝난 것이면 할 일이 없다
  if (child !== token) return
  // 읽다가 실패한 것이면 아직 살아 있을 수 있다
  await stop($)
  // 업데이트했으면 새 버전을 띄운다. 첫 화면이 올 때까지 업데이트 중이라는 화면을 그대로 둔다.
  if (code === 0 && restart) await start($)
  else if (code === 0) await quit($)
  else await show($, { lines: [], notice: (await texts($)).stopped(errors.trim()) })
}

async function start($: EngineInterface) {
  if (child || isStarting || isInstalling || !isOpen) return
  isStarting = true
  try {
    const bin = await program($)
    if (!bin || !isOpen) return
    const { token } = await $.process.open({ argv: [bin, '--embed'] })
    child = token
    // 띄우는 사이에 패널이 닫혔다
    if (!isOpen) {
      await stop($)
      return
    }
    if (size) send($, [size])
    void follow($, token)
  } catch (e) {
    await show($, { lines: [], notice: (await texts($)).stopped(String(e)) })
  } finally {
    isStarting = false
  }
}

/** 패널을 연다. 접혀 있었으면 켜 둔 agentree를 그대로 이어서 보여준다. */
async function open($: EngineInterface, isWhole: boolean) {
  isOpen = true
  await update($, folded, () => null)
  await $.ui.open({
    id: PANE,
    title: 'Agentree',
    focus: true,
    rows: 24,
    columns: 100,
    // 옆에 둘 때만 깔리는 회색 배경을 없애 프롬프트 위에 둘 때와 같게 한다
    backgroundColor: 'transparent',
    ...(isWhole ? { placement: 'full' as const } : {}),
  })
  if (!child && !isStarting && !isInstalling) await show($, EMPTY)
  await start($)
}

/** 패널을 접어 프롬프트 위의 한 줄만 남긴다. */
async function fold($: EngineInterface, from: Folded) {
  isFolding = true
  try {
    await $.ui.close({ id: PANE })
    await update($, folded, () => from)
  } finally {
    isFolding = false
  }
}

async function quit($: EngineInterface) {
  isOpen = false
  await update($, folded, () => null)
  await $.ui.close({ id: PANE })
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
      description: (await texts($)).command,
    })
    const started = await next(e)
    // 패널을 연 채 플러그인이 새 버전으로 바뀌면 agentree가 함께 끝난다. 다시 띄운다.
    if (!isOpen && (await $.ui.panes()).some(p => p.id === PANE)) {
      isOpen = true
      await start($)
    }
    return started
  })

  on('command.run', { command: 'agentree' }, async ($, e) => {
    const isFull = e.args.trim() === 'full'
    const panes = await $.ui.panes()
    if (!isFull && panes.some(p => p.id === PANE && p.isPlaced)) {
      await $.ui.close({ id: PANE })
      return {}
    }
    await open($, isFull)
    return {}
  })

  on('ui.close', { id: PANE }, async ($, e, next) => {
    const closed = await next(e)
    if (isFolding) return closed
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

  // 접힌 패널. 화살표는 펼쳐질 쪽을 가리킨다.
  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    const from = await read($, folded)
    if (!from || e.props.hasSurvey) return next(e)
    const { Box, Button } = $.ui.resolve(e)
    return (
      <Box justifyContent="flex-end">
        <Button key="unfold" plain onPress={() => open($, false)}>
          {from === 'dock' ? '◂ Agentree' : '▴ Agentree'}
        </Button>
      </Box>
    )
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) => {
    const { lines, notice, button } = await read($, view)
    if (e.surface !== 'terminal' && e.surface !== 'desktop') {
      const { Text } = $.ui.resolve(e)
      return <Text>{(await texts($)).terminalOnly}</Text>
    }
    isFull = e.props.placement === 'full'
    const { Box, Button, Client, Text } = $.ui.resolve(e)
    if (notice) {
      return (
        <Box flexDirection="column" gap={1}>
          <Text>{notice}</Text>
          {button && (
            <Button key="install" autoFocus onPress={() => setUp($)}>
              {button}
            </Button>
          )}
        </Box>
      )
    }
    const from = e.props.placement === 'inline' ? 'inline' : 'dock'
    return (
      <Box width={e.props.bodyColumns} height={e.props.scroll.bodyRows}>
        {!isFull && (
          <Box width={2} flexShrink={0}>
            <Button key="fold" plain onPress={() => fold($, from)}>
              {from === 'dock' ? '▸' : '▾'}
            </Button>
          </Box>
        )}
        <Box flexGrow={1} height="100%">
          <Client
            key="screen"
            module="./screen.tsx"
            props={{ lines }}
            width="100%"
            height="100%"
            autoFocus
          />
        </Box>
      </Box>
    )
  })
}
