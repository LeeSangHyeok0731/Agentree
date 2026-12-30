import { expect, test } from 'claude-code/testing'

import { fit, layout } from '../hooks/layout'
import type { Row } from '../types'

const row = (id: string, depth: number, active: boolean): Row => ({
  id,
  depth,
  active,
  state: active ? 'running' : 'done',
  symbol: active ? '●' : '✓',
  model: 'opus',
  name: `이름 ${id}`,
  time: '1m 00s',
})
const ROWS = [row('s1', 0, true), row('a1', 1, true), row('b1', 2, false), row('a2', 1, false), row('s2', 0, false)]

test('필터와 접기에 맞춰 가지를 그린다', () => {
  const draw = (all: boolean, folded: string[] = []) =>
    layout(ROWS, { all, folded }).map(l => `${l.branch}${l.row.id}${l.hidden ? `+${l.hidden}` : ''}`)
  expect(draw(true)).toEqual(['s1', '├─ a1', '│  └─ b1', '└─ a2', 's2'])
  expect(draw(false)).toEqual(['s1', '└─ a1'])
  expect(draw(true, ['a1'])).toEqual(['s1', '├─ a1+1', '└─ a2', 's2'])
  expect(draw(true, ['s1'])).toEqual(['s1+3', 's2'])
})

test('한글은 두 칸으로 세어 자른다', () => {
  expect(fit('한글', 6)).toBe('한글  ')
  expect(fit('한글이름', 6)).toBe('한글… ')
  expect(fit('abc', 0)).toBe('')
})

test('받은 트리를 그리고 버튼으로 필터를 바꾸고 접는다', async ($, on) => {
  const pieces = [`${JSON.stringify({ rows: ROWS })}\n`]
  on('ui.panes', () => ({ value: [] }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('env.get', () => ({ value: undefined }))
  on('process.run', () => ({
    value: { exitCode: 0, stdout: 'agentree 0.17.1 rows 1\n', stderr: '', isStdoutTruncated: false, isStderrTruncated: false },
  }))
  on('process.open', () => ({ value: {} }))
  on('process.read', () => {
    const text = pieces.shift()
    if (text === undefined) return new Promise<never>(() => {})
    return { value: { stream: 'stdout' as const, text } }
  })

  await $.command.run({
    command: 'agentree',
    args: '',
    origin: { kind: 'composer' },
    presentation: { isFullscreen: true, columns: 200 },
  })
  const ui = await $.ui.mount({
    plugin: 'agentree',
    component: 'Pane',
    requestId: 'agentree',
    surface: 'terminal',
    props: {
      title: 'Agentree',
      isFocused: true,
      bodyColumns: 50,
      placement: 'dock',
      scroll: { offset: 0, bodyRows: 20 },
      view: {},
    },
  })
  // agentree의 출력은 따로 도는 반복문이 받아 그린다
  for (let i = 0; i < 100 && !(await ui.find({ type: 'Text', text: /이름 a1/ })); i++) await ui.redraw()
  expect(await ui.find({ type: 'Text', text: /이름 a1/ })).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /이름 s2/ })).toBeUndefined()
  await ui.press({ key: 'filter' })
  expect(await ui.find({ type: 'Text', text: /이름 s2/ })).toBeDefined()
  await ui.press({ key: 's1' })
  expect(await ui.find({ type: 'Text', text: /이름 a1/ })).toBeUndefined()
  await ui.unmount()
})
