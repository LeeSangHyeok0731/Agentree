import { atom, read, update } from 'claude-code'
import type { Child, EngineInterface } from 'claude-code'

import type { View } from '../types'
import { lastSize } from './input'
import { install } from './install'
import { locate } from './locate'
import { isCurrent, isRunning, launch, receive, send, stop } from './process'
import { texts } from './texts'
import { watchUpdate } from './update'

export const PANE = 'agentree'
const EMPTY: View = { lines: [] }

const view = atom({ plugin: 'agentree', key: 'view' } as const, EMPTY, { shape: 'view-1' })

const folded = atom({ plugin: 'agentree', key: 'folded' } as const, false)

/** 패널이 열려 있거나 접혀 있다. 띄우는 사이에 닫혔으면 agentree를 켜지 않는다. */
let isOpen = false
/** 접느라 패널을 닫는 중이다. agentree는 끄지 않는다. */
let isFolding = false
/** agentree를 찾아 띄우는 중이다. 겹쳐 불러도 하나만 띄운다. */
let isStarting = false
/** 설치하는 중이다. 패널을 닫아도 설치는 계속된다. */
let isInstalling = false

// atom은 선언한 파일에서만 읽고 쓸 수 있어 읽는 함수를 내보낸다
export function currentView($: EngineInterface): Promise<View> {
  return read($, view)
}

export function isFolded($: EngineInterface): Promise<boolean> {
  return read($, folded)
}

/** 접힌 줄에 남길 제목. agentree가 그린 첫 줄(`Agentree · 폴더`)에서 굵은 글자만 읽어 오른쪽의 한/영 알림은 뺀다. */
export async function title($: EngineInterface): Promise<string> {
  const [header = []] = (await read($, view)).lines
  const text = header.filter(run => run.b).map(run => run.t).join('').trim()
  return text || 'Agentree'
}

async function show($: EngineInterface, next: View) {
  await update($, view, () => next)
}

/** 화면 대신 안내를 보여준다. button이 있으면 설치 단추를 함께 둔다. */
async function tell($: EngineInterface, notice: string, button?: string) {
  await show($, { lines: [], notice, ...(button ? { button } : {}) })
}

/** 띄울 수 있는 agentree. 없으면 이유를 보여주고 undefined. */
async function program($: EngineInterface): Promise<string | undefined> {
  const located = await locate($)
  if (located.kind === 'found') return located.bin
  const t = await texts($)
  if (located.kind === 'mismatch') await tell($, t.mismatch(located.version))
  else if (located.canInstall) await tell($, t.offer, t.install)
  else await tell($, t.missing)
  return undefined
}

/** 패널의 설치 단추. 끝나면 그 자리에서 연다. */
export async function setUp($: EngineInterface) {
  if (isInstalling) return
  isInstalling = true
  const t = await texts($)
  try {
    await tell($, t.installing)
    await install($)
  } catch (e) {
    const reason = e instanceof Error ? e.message : String(e)
    await tell($, t.failed(reason), t.retry)
    return
  } finally {
    isInstalling = false
  }
  await start($)
}

/** agentree가 끝날 때까지 보내는 화면을 받아 그린다. */
async function follow($: EngineInterface, token: Child) {
  let restart = false
  const { code, errors } = await receive($, token, async messages => {
    if (messages.some(m => m.restart)) restart = true
    if (messages.some(m => m.bell)) $.ui.toast((await texts($)).waiting)
    // 밀린 화면은 건너뛰고 마지막 것만 그린다
    const lines = messages.filter(m => m.lines).pop()?.lines
    if (lines) await show($, { lines })
  })
  // 패널을 닫아서 끝난 것이면 할 일이 없다
  if (!isCurrent(token)) return
  // 읽다가 실패한 것이면 아직 살아 있을 수 있다
  await stop($)
  // 업데이트했으면 새 버전을 띄운다. 첫 화면이 올 때까지 업데이트 중이라는 화면을 그대로 둔다.
  if (code === 0 && restart) await start($)
  else if (code === 0) await quit($)
  else await tell($, (await texts($)).stopped(errors.trim()))
}

async function start($: EngineInterface) {
  if (isRunning() || isStarting || isInstalling || !isOpen) return
  isStarting = true
  try {
    const bin = await program($)
    if (!bin || !isOpen) return
    const token = await launch($, bin)
    // 띄우는 사이에 패널이 닫혔다
    if (!isOpen) {
      await stop($)
      return
    }
    const size = lastSize()
    if (size) send($, [size])
    void follow($, token)
  } catch (e) {
    await tell($, (await texts($)).stopped(String(e)))
  } finally {
    isStarting = false
  }
}

/** 패널을 연다. 접혀 있었으면 켜 둔 agentree를 그대로 이어서 보여준다. */
export async function open($: EngineInterface, isWhole: boolean) {
  isOpen = true
  watchUpdate($)
  await update($, folded, () => false)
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
  if (!isRunning() && !isStarting && !isInstalling) await show($, EMPTY)
  await start($)
}

/** 패널을 연 채 플러그인이 새 버전으로 바뀌면 agentree가 함께 끝난다. 다시 띄운다. */
export async function resume($: EngineInterface) {
  if (isOpen || !(await $.ui.panes()).some(p => p.id === PANE)) return
  isOpen = true
  watchUpdate($)
  await start($)
}

/** 패널을 접어 프롬프트 위의 한 줄만 남긴다. */
export async function fold($: EngineInterface) {
  isFolding = true
  try {
    await $.ui.close({ id: PANE })
    await update($, folded, () => true)
  } finally {
    isFolding = false
  }
}

async function quit($: EngineInterface) {
  isOpen = false
  await update($, folded, () => false)
  await $.ui.close({ id: PANE })
}

/** 패널이 닫혔다. 접은 것이 아니면 agentree도 끈다. */
export async function closed($: EngineInterface) {
  if (isFolding) return
  isOpen = false
  await stop($)
}
