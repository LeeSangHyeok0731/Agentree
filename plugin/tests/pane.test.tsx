import { expect, test } from 'claude-code/testing'

const PANE = {
  plugin: 'agentree',
  component: 'Pane',
  requestId: 'agentree',
  surface: 'terminal',
  props: {
    title: 'Agentree',
    isFocused: true,
    bodyColumns: 60,
    placement: 'dock',
    scroll: { offset: 0, bodyRows: 10 },
    view: {},
  },
} as const

const COMMAND = {
  command: 'agentree',
  args: '',
  origin: { kind: 'composer' },
  presentation: { isFullscreen: true, columns: 200 },
} as const

test('agentree가 보낸 화면을 그리고 크기와 키를 돌려보낸다', async ($, on) => {
  const sent: string[] = []
  const frame = JSON.stringify({ lines: [[{ t: '한글 트리', c: 'green', b: true }]] })
  // 줄 중간에서 끊겨 와도 이어 붙인다
  const pieces = [frame.slice(0, 12), `${frame.slice(12)}\n`]
  on('ui.panes', () => ({ value: [] }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('env.get', () => ({ value: undefined }))
  on('process.run', () => ({
    value: { exitCode: 0, stdout: 'agentree 0.17.1 embed 1\n', stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  }))
  on('process.open', () => ({ value: {} }))
  on('process.send', (_, e) => {
    if ('text' in e) sent.push(e.text)
    return { value: undefined }
  })
  on('process.read', () => {
    const text = pieces.shift()
    if (text === undefined) return new Promise<never>(() => {})
    return { value: { stream: 'stdout' as const, text } }
  })

  await $.command.run(COMMAND)
  const ui = await $.ui.mount(PANE)
  expect((await ui.find({ in: 'screen', type: 'Text', text: /한글 트리/ }))?.text).toBe('한글 트리')

  await ui.resize({ in: 'screen', columns: 60, rows: 10 })
  await ui.key({ in: 'screen', key: 'down' })
  await ui.key({ in: 'screen', key: 'N', shift: true })
  await ui.unmount()

  const messages = sent.join('').trim().split('\n').map(line => JSON.parse(line))
  expect(messages).toEqual([
    { cols: 60, rows: 10 },
    { key: 'down' },
    { key: 'N', shift: true },
  ])
})

test('--embed를 모르는 이전 버전은 실행하지 않고 안내한다', async ($, on) => {
  let opened = false
  on('ui.panes', () => ({ value: [] }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('env.get', (_, e) => ({ value: e.name === 'LANG' ? 'ko_KR.UTF-8' : undefined }))
  on('process.run', () => ({
    value: { exitCode: 0, stdout: 'agentree 0.17.1\n', stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  }))
  on('process.open', () => {
    opened = true
    return { value: {} }
  })

  await $.command.run(COMMAND)
  const ui = await $.ui.mount(PANE)
  expect((await ui.find({ type: 'Text' }))?.text).toMatch(/업데이트/)
  expect(opened).toBe(false)
  await ui.unmount()
})

test('업데이트하고 끝나면 패널을 닫지 않고 새 agentree를 띄운다', async ($, on) => {
  const line = (m: object) => ({ value: { stream: 'stdout' as const, text: `${JSON.stringify(m)}\n` } })
  const runs = [
    [line({ lines: [[{ t: '업데이트 중' }]] }), line({ restart: true }), { value: { exit: { code: 0, signal: null } } }],
    [line({ lines: [[{ t: '새 버전 화면' }]] })],
  ]
  let opened = 0
  let closed = false
  on('ui.panes', () => ({ value: [] }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('ui.close', () => {
    closed = true
    return { value: undefined }
  })
  on('env.get', () => ({ value: undefined }))
  on('process.run', () => ({
    value: { exitCode: 0, stdout: 'agentree 0.18.0 embed 1\n', stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  }))
  on('process.open', () => {
    opened += 1
    return { value: {} }
  })
  on('process.send', () => ({ value: undefined }))
  on('process.read', () => runs[opened - 1]?.shift() ?? new Promise<never>(() => {}))

  await $.command.run(COMMAND)
  const ui = await $.ui.mount(PANE)
  let found
  for (let i = 0; i < 50 && !found; i++) {
    await ui.redraw()
    found = await ui.find({ in: 'screen', type: 'Text', text: /새 버전 화면/ })
  }
  expect(found?.text).toBe('새 버전 화면')
  expect(opened).toBe(2)
  expect(closed).toBe(false)
  await ui.unmount()
})

const WINDOWS: Record<string, string> = {
  OS: 'Windows_NT',
  LOCALAPPDATA: 'C:\\Local',
  APPDATA: 'C:\\Roaming',
  SystemRoot: 'C:\\Windows',
}
const INSTALLED = 'C:\\Local\\Agentree\\bin\\agentree.exe'
const SHA = 'ab'.repeat(32)
const SETUP = 'https://github.com/LeeSangHyeok0731/Agentree/releases/download/v9.9.9/Agentree_9.9.9_x64-setup.exe'

/** agentree가 없는 Windows. 설치 스크립트를 실행하면 설치 폴더에 생긴다. */
type On = Parameters<Extract<Parameters<typeof test>[1], (...args: never[]) => unknown>>[1]
function emptyWindows(on: On, { language, url }: { language: string; url: string }) {
  const seen = { scripts: [] as (Record<string, string> | undefined)[], opened: [] as string[] }
  const ran = (stdout: string) => ({
    value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  })
  on('ui.panes', () => ({ value: [] }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('env.get', (_, e) => ({ value: WINDOWS[e.name] }))
  on('fs.read', () => ({ value: `${language}\n` }))
  on('http.fetch', () => {
    const assets = [{ name: 'Agentree_9.9.9_x64-setup.exe', digest: `sha256:${SHA}`, browser_download_url: url }]
    return { value: { status: 200, ok: true, headers: {}, text: JSON.stringify({ assets }) } }
  })
  on('process.run', (_, e) => {
    const bin = e.argv[0] ?? ''
    if (bin.endsWith('powershell.exe')) {
      seen.scripts.push(e.init?.env)
      return ran('')
    }
    if (bin === INSTALLED && seen.scripts.length > 0) return ran('agentree 9.9.9 embed 1\n')
    throw new Error('ENOENT')
  })
  on('process.open', (_, e) => {
    seen.opened.push(e.argv[0] ?? '')
    return { value: {} }
  })
  on('process.send', () => ({ value: undefined }))
  let isDrawn = false
  on('process.read', () => {
    if (isDrawn) return new Promise<never>(() => {})
    isDrawn = true
    return { value: { stream: 'stdout' as const, text: `${JSON.stringify({ lines: [[{ t: 'tree' }]] })}\n` } }
  })
  return seen
}

test('agentree가 없으면 묻고, 단추를 누르면 설치한 뒤 그 자리에서 연다', async ($, on) => {
  const seen = emptyWindows(on, { language: 'ko', url: SETUP })
  await $.command.run(COMMAND)
  const ui = await $.ui.mount(PANE)
  expect((await ui.find({ type: 'Text' }))?.text).toMatch(/설치되어 있지 않습니다/)
  // 누르기 전에는 아무것도 받지 않는다
  expect(seen.scripts).toEqual([])

  await ui.press({ key: 'install' })
  let found
  for (let i = 0; i < 50 && !found; i++) {
    await ui.redraw()
    found = await ui.find({ in: 'screen', type: 'Text', text: /tree/ })
  }
  expect(found?.text).toBe('tree')
  expect(seen.scripts).toEqual([{ AGENTREE_SETUP_URL: SETUP, AGENTREE_SETUP_SHA256: SHA }])
  expect(seen.opened).toEqual([INSTALLED])
  await ui.unmount()
})

test('다른 곳에 있는 파일은 받지 않고, 한국어가 아니면 영어로 알린다', async ($, on) => {
  const seen = emptyWindows(on, { language: 'de', url: 'https://example.com/Agentree_9.9.9_x64-setup.exe' })
  await $.command.run(COMMAND)
  const ui = await $.ui.mount(PANE)
  await ui.press({ key: 'install' })
  let found
  for (let i = 0; i < 50 && !found; i++) {
    await ui.redraw()
    found = await ui.find({ type: 'Text', text: /Could not install/ })
  }
  expect(found?.text).toMatch(/no setup file/)
  expect(seen.scripts).toEqual([])
  expect(seen.opened).toEqual([])
  await ui.unmount()
})

/** 시험하는 환경에는 있지만 타입에는 없다 */
declare function setTimeout(run: () => void, ms: number): unknown

/** 여는 데 시간이 걸리는 agentree. 켠 수와 끈 수를 센다. */
function slowStart(on: On) {
  const seen = { opened: 0, closed: 0, isPlaced: false, release: () => {} }
  const gate = new Promise<void>(resolve => {
    seen.release = resolve
  })
  on('ui.panes', () => ({
    value: seen.isPlaced ? [{ id: 'agentree', title: 'Agentree', isPlaced: true, isShown: true, isFocused: true }] : [],
  }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('ui.close', () => ({ value: undefined }))
  on('env.get', () => ({ value: undefined }))
  on('process.run', () => ({
    value: { exitCode: 0, stdout: 'agentree 0.18.0 embed 1\n', stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  }))
  on('process.open', async () => {
    seen.opened++
    await gate
    return { value: {} }
  })
  on('process.close', () => {
    seen.closed++
    return { value: undefined }
  })
  on('process.send', () => ({ value: undefined }))
  on('process.read', () => new Promise<never>(() => {}))
  return seen
}

test('여는 중에 또 열어도 agentree는 하나만 켠다', async ($, on) => {
  const seen = slowStart(on)
  const first = $.command.run(COMMAND)
  const second = $.command.run(COMMAND)
  setTimeout(seen.release, 50)
  await Promise.all([first, second])
  expect(seen.opened).toBe(1)
})

test('여는 중에 닫으면 agentree를 남기지 않는다', async ($, on) => {
  const seen = slowStart(on)
  const opening = $.command.run(COMMAND)
  while (seen.opened === 0) await new Promise<void>(resolve => setTimeout(resolve, 1))
  seen.isPlaced = true
  await $.command.run(COMMAND)
  seen.release()
  await opening
  expect(seen.closed).toBe(1)
})

test('화살표로 접으면 agentree를 켜 둔 채 한 줄만 남기고, 누르면 그대로 펼친다', async ($, on) => {
  const seen = slowStart(on)
  seen.release()
  const band = {
    plugin: 'agentree',
    component: 'AbovePrompt',
    surface: 'terminal',
    props: { hasSurvey: false, isCollapsed: false, isWorking: false, maxRows: 10, bodyColumns: 80, scroll: { offset: 0, bodyRows: 10 }, view: {} },
  } as const
  await $.command.run(COMMAND)
  for (const [placement, arrow] of [['dock', '◂'], ['inline', '▴']] as const) {
    const pane = await $.ui.mount({ ...PANE, props: { ...PANE.props, placement } })
    await pane.press({ key: 'fold' })
    await pane.unmount()
    expect(seen.closed).toBe(0)

    const row = await $.ui.mount(band)
    expect((await row.find({ key: 'unfold' }))?.text).toBe(`${arrow} Agentree`)
    await row.press({ key: 'unfold' })
    await row.redraw()
    expect(await row.find({ key: 'unfold' })).toBe(undefined)
    await row.unmount()
    expect(seen.opened).toBe(1)
  }
})
