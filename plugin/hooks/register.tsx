import type { Register } from 'claude-code'

import type { Post } from '../types'
import { unsent } from './input'
import { PANE, closed, currentView, fold, isFolded, open, resume, setUp, title } from './pane'
import { isRunning, send } from './process'
import { texts } from './texts'
import { pluginUpdate, updatePlugin } from './update'

/** 창 전체로 열려 있다 */
let isFull = false

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: 'agentree',
      description: (await texts($)).command,
    })
    const started = await next(e)
    await resume($)
    return started
  })

  on('command.run', { command: 'agentree' }, async ($, e) => {
    const isWhole = e.args.trim() === 'full'
    const isUpdate = e.args.trim() === 'update'
    const panes = await $.ui.panes()
    if (isUpdate) {
      if (!panes.some(p => p.id === PANE && p.isPlaced)) await open($, false)
      // 다시 불러오기는 이 명령이 끝나야 할 수 있어 기다리지 않는다
      $.clock.after(0, () => void updatePlugin($))
      return {}
    }
    if (!isWhole && panes.some(p => p.id === PANE && p.isPlaced)) {
      await $.ui.close({ id: PANE })
      return {}
    }
    await open($, isWhole)
    return {}
  })

  on('ui.close', { id: PANE }, async ($, e, next) => {
    const answer = await next(e)
    await closed($)
    return answer
  })

  on('ui.message', { requestId: PANE, element: 'screen' }, async ($, e, next) => {
    send($, unsent(e.data as Post))
    return next(e)
  })

  // 패널이 키보드를 가진 동안의 키. 전체 화면에서는 오지 않고 screen.tsx가 받는다.
  // Esc는 프롬프트로 돌아가는 키로 남긴다.
  on('ui.key', { component: 'Pane', requestId: PANE }, ($, e, next) => {
    if (!isRunning() || e.key === 'escape') return next(e)
    const { key, ctrl, shift, meta } = e
    send($, [{ key, ctrl, shift, meta }])
    return {}
  })

  // 창 전체로 열면 Tab은 키로 오지 않고 초점을 닫기 단추로 옮긴다. 그 자리에 두고 Tab으로 넘긴다.
  on('ui.focus', { component: 'Pane', requestId: PANE }, ($, e, next) => {
    if (!isFull || !isRunning() || e.element !== undefined) return next(e)
    send($, [{ key: 'tab' }])
    return { deny: 'Tab은 agentree가 쓴다' }
  })

  // 접힌 패널. 패널의 제목 줄만 남기고, 눈에 띄게 줄 전체에 배경을 깐다.
  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    if (!(await isFolded($)) || e.props.hasSurvey) return next(e)
    const { Box, Button, Text } = $.ui.resolve(e)
    return (
      <Box width={e.props.bodyColumns} height={1} overflow="hidden" backgroundColor="claude">
        <Button key="unfold" plain onPress={() => open($, false)}>
          <Text bold color="inverseText" backgroundColor="claude">
            {` ▾ ${await title($)} `}
          </Text>
        </Button>
      </Box>
    )
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) => {
    // 차례로 기다리며 읽으면 그 사이에 온 화면을 놓치므로 함께 읽는다
    const [{ lines, notice, button }, news] = await Promise.all([currentView($), pluginUpdate($)])
    if (e.surface !== 'terminal' && e.surface !== 'desktop') {
      const { Text } = $.ui.resolve(e)
      return <Text>{(await texts($)).terminalOnly}</Text>
    }
    isFull = e.props.placement === 'full'
    const { Box, Button, Client, Text } = $.ui.resolve(e)
    const line =
      news?.step === 'available' || news?.step === 'failed' ? (
        <Button key="update" plain onPress={() => updatePlugin($)}>
          {news.text}
        </Button>
      ) : (
        news && <Text dimColor>{news.text}</Text>
      )
    if (notice) {
      return (
        <Box flexDirection="column" gap={1}>
          <Text>{notice}</Text>
          {button && (
            <Button key="install" autoFocus onPress={() => setUp($)}>
              {button}
            </Button>
          )}
          {line}
        </Box>
      )
    }
    const { bodyRows } = e.props.scroll
    return (
      <Box flexDirection="column" width={e.props.bodyColumns} height={bodyRows}>
        <Box width="100%" height={line ? bodyRows - 1 : bodyRows}>
          {!isFull && (
            <Box width={2} flexShrink={0}>
              <Button key="fold" plain onPress={() => fold($)}>
                {e.props.placement === 'inline' ? '▾' : '▸'}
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
        {line && (
          <Box height={1} flexShrink={0} overflow="hidden">
            {line}
          </Box>
        )}
      </Box>
    )
  })
}
