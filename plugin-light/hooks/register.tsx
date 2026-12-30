import { atom, read, update } from 'claude-code'
import type { Child, EngineInterface, Register } from 'claude-code'

import type { Row, Tree, View } from '../types'
import { fit, layout, width } from './layout'

const PANE = 'agentree'
const DOWNLOAD = 'https://github.com/LeeSangHyeok0731/Agentree/releases'
/** 이 플러그인이 아는 `--rows` 형식의 버전 */
const PROTOCOL = 'rows 1'
const EMPTY: Tree = { rows: [] }
const FIRST_VIEW: View = { all: false, folded: [] }

const STATE_COLORS: Record<Row['state'], string> = {
  running: 'green',
  waiting: 'yellow',
  done: 'blue',
  ended: 'gray',
  unknown: 'yellow',
}
const MODEL_COLORS: Record<string, string> = {
  opus: 'magenta',
  sonnet: 'cyan',
  haiku: 'green',
  fable: 'yellow',
}

const tree = atom({ plugin: 'agentree', key: 'tree' } as const, EMPTY, { shape: 'tree-1' })
const view = atom({ plugin: 'agentree', key: 'view' } as const, FIRST_VIEW, { shape: 'view-light-1' })

let child: Child | undefined

async function show($: EngineInterface, next: Tree) {
  await update($, tree, () => next)
}

/** 이 컴퓨터의 agentree. 개발 중에는 AGENTREE_BIN으로 바꾼다. */
async function program($: EngineInterface) {
  return (await $.env.get('AGENTREE_BIN')) || 'agentree'
}

/** 띄울 수 없으면 그 이유. 이전 버전에 바로 --rows를 주면 터미널에 TUI를 그려 버리므로 먼저 묻는다. */
async function problem($: EngineInterface, bin: string): Promise<string | undefined> {
  try {
    const { stdout } = await $.process.run([bin, '--rows', '--version'])
    if (stdout.trim().endsWith(PROTOCOL)) return undefined
    return `설치된 버전(${stdout.trim()})과 플러그인이 맞지 않습니다. 둘 다 최신으로 업데이트해 주세요: ${DOWNLOAD}`
  } catch {
    return `agentree 명령을 찾지 못했습니다. 설치한 뒤 Claude Code를 다시 켜 주세요: ${DOWNLOAD}`
  }
}

/** agentree가 끝날 때까지 보내는 트리를 받아 그린다. */
async function follow($: EngineInterface, token: Child) {
  let rest = ''
  let errors = ''
  try {
    for (;;) {
      const piece = await $.process.read({ token })
      if ('exit' in piece) break
      if (!('text' in piece)) continue
      if (piece.stream === 'stderr') {
        errors = (errors + piece.text).slice(-500)
        continue
      }
      const lines = (rest + piece.text).split('\n')
      rest = lines.pop() ?? ''
      // 매번 전체가 오므로 밀린 것은 건너뛰고 마지막 것만 그린다
      const last = lines.filter(Boolean).pop()
      if (last) await show($, { rows: JSON.parse(last).rows })
    }
  } catch (e) {
    errors ||= String(e)
  }
  // 패널을 닫아서 끝난 것이면 할 일이 없다
  if (child !== token) return
  child = undefined
  await show($, { rows: [], notice: `agentree가 멈췄습니다. ${errors.trim()}` })
}

async function start($: EngineInterface) {
  if (child) return
  await show($, EMPTY)
  const bin = await program($)
  const notice = await problem($, bin)
  if (notice) {
    await show($, { rows: [], notice })
    return
  }
  const { token } = await $.process.open({ argv: [bin, '--rows'] })
  child = token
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
      description: '세션과 서브에이전트 트리를 옆에 띄우거나 닫습니다',
    })
    return next(e)
  })

  on('command.run', { command: 'agentree' }, async $ => {
    const panes = await $.ui.panes()
    if (panes.some(p => p.id === PANE && p.isPlaced)) {
      await $.ui.close({ id: PANE })
      return {}
    }
    await $.ui.open({ id: PANE, title: 'Agentree', focus: true, rows: 16, columns: 60 })
    await start($)
    return {}
  })

  on('ui.close', { id: PANE }, async ($, e, next) => {
    const closed = await next(e)
    await stop($)
    return closed
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) => {
    const { Box, Button, Text } = $.ui.resolve(e)
    const { rows, notice } = await read($, tree)
    const current = await read($, view)
    if (notice) return <Text>{notice}</Text>

    const lines = layout(rows, current)
    const running = rows.filter(row => row.state === 'running' || row.state === 'waiting').length
    const fold = (id: string) =>
      update($, view, v => ({
        ...v,
        folded: v.folded.includes(id) ? v.folded.filter(f => f !== id) : [...v.folded, id],
      }))

    return (
      <Box flexDirection="column">
        <Box gap={2}>
          <Text bold>실행 중 {running}</Text>
          <Button key="filter" autoFocus onPress={() => update($, view, v => ({ ...v, all: !v.all }))}>
            {current.all ? '활성만 보기' : `전체 보기 (${rows.length})`}
          </Button>
        </Box>
        {lines.length === 0 && <Text dimColor>실행 중인 세션이 없습니다.</Text>}
        <Box flexDirection="column" overflowY="scroll">
          {lines.map(({ row, branch, hasChildren, hidden }) => {
            const model = row.model ?? '?'
            const time = row.time ?? '-'
            const mark = hidden > 0 ? `▸${hidden} ` : ''
            const used = width(`${branch}${row.symbol} ${model} ${mark} ${time}`)
            const isOver = row.state === 'done' || row.state === 'ended'
            const parts = [
              <Text dimColor>{branch}</Text>,
              <Text color={STATE_COLORS[row.state]}>{row.symbol} </Text>,
              <Text color={MODEL_COLORS[model]}>{model} </Text>,
              <Text dimColor={isOver}>
                {mark}
                {fit(row.name, e.props.bodyColumns - used)}
              </Text>,
              <Text dimColor> {time}</Text>,
            ]
            return hasChildren ? (
              <Button key={row.id} plain onPress={() => fold(row.id)}>
                {parts}
              </Button>
            ) : (
              <Text wrap="clip">{parts}</Text>
            )
          })}
        </Box>
      </Box>
    )
  })
}
