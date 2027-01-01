/** 같은 모양으로 이어진 글자 조각. `agentree --embed`가 보내는 그대로다. */
export type Run = {
  t: string
  c?: string
  bg?: string
  b?: true
  d?: true
  i?: true
  u?: true
  r?: true
}

/** `agentree --embed`가 보내는 한 줄. 화면, 알림음, 업데이트한 뒤 다시 띄워 달라는 요청 중 하나다. */
export type Message = { lines?: Run[][]; bell?: true; restart?: true }

export type View = {
  lines: Run[][]
  /** 화면 대신 보여줄 안내 */
  notice?: string
  /** 안내 아래에 둘 설치 단추의 이름 */
  button?: string
}

/** 플러그인 자신의 업데이트. 없으면 null. */
export type PluginUpdate = {
  /** 이 상태를 적은 버전(커밋) */
  from: string
  step: 'available' | 'updating' | 'failed' | 'reload' | 'latest'
  /** 패널 아래에 보여줄 안내 */
  text: string
} | null

export type Key = {
  /** 몇 번째로 누른 키인지. 다시 받은 키를 거르는 데 쓴다. */
  n: number
  key: string
  ctrl?: true
  shift?: true
  meta?: true
}

export type Size = { cols: number; rows: number }

/** 마우스로 누른 칸. 그 자리에 링크가 있으면 agentree가 연다. */
export type Click = { n: number; x: number; y: number }

/** 화면(screen.tsx)이 보내는 크기와 최근 키, 누른 칸 */
export type Post = Size & { id: string; keys: (Key | Click)[] }

declare module 'claude-code' {
  interface PluginState {
    agentree: { view: Shaped<View>; folded: boolean; update: PluginUpdate }
  }
}
