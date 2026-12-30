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
  on('env.get', () => ({ value: undefined }))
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
