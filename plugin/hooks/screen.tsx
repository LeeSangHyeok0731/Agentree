import type { ClientModule } from 'claude-code'

import type { Click, Key, Post, Run } from '../types'

type State = { id: string; cols: number; rows: number; count: number; keys: (Key | Click)[] }

// 한 프레임에 post는 하나만 전달되므로, 빨리 친 키를 잃지 않게 최근 키를 겹쳐 보낸다.
const KEPT_KEYS = 64

/** `agentree --embed`가 보낸 화면을 그리고, 크기와 키를 돌려보낸다. */
const Screen: ClientModule<{ lines: Run[][] }, State> = ({ lines }, surface) => {
  const { Box, Text } = surface.elements
  let state = surface.state
  if (!state) {
    const fresh: State = { id: String(Math.random()), cols: 0, rows: 0, count: 0, keys: [] }
    state = fresh
    surface.setState(fresh)
    surface.onKey(({ key, ctrl, shift, meta }) => {
      fresh.count += 1
      const pressed: Key = { n: fresh.count, key }
      if (ctrl) pressed.ctrl = true
      if (shift) pressed.shift = true
      if (meta) pressed.meta = true
      fresh.keys = [...fresh.keys, pressed].slice(-KEPT_KEYS)
      send(fresh)
    })
    surface.onPointer(({ type, button, x, y }) => {
      if (type !== 'down' || button !== 'left') return
      fresh.count += 1
      fresh.keys = [...fresh.keys, { n: fresh.count, x, y }].slice(-KEPT_KEYS)
      send(fresh)
    })
  }
  const { columns, rows } = surface
  if (columns > 0 && rows > 0 && (columns !== state.cols || rows !== state.rows)) {
    state.cols = columns
    state.rows = rows
    send(state)
  }

  function send({ id, cols, rows, keys }: State) {
    const post: Post = { id, cols, rows, keys }
    surface.post(post)
  }

  return (
    <Box flexDirection="column" width="100%" height="100%">
      {lines.map(runs => (
        <Text wrap="clip">
          {runs.map(run => (
            <Text
              color={run.c}
              backgroundColor={run.bg}
              bold={run.b}
              dimColor={run.d}
              italic={run.i}
              underline={run.u}
              inverse={run.r}
            >
              {run.t}
            </Text>
          ))}
        </Text>
      ))}
    </Box>
  )
}

export default Screen
