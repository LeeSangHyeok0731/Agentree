/** 트리 한 줄. `agentree --rows`가 보내는 그대로다. */
export type Row = {
  id: string
  depth: number
  state: 'running' | 'waiting' | 'done' | 'ended' | 'unknown'
  symbol: string
  model: string | null
  name: string
  time: string | null
  /** 실행 중이거나 실행 중인 자손이 있다 */
  active: boolean
}

/** notice가 있으면 트리 대신 보여준다 */
export type Tree = { rows: Row[]; notice?: string }

export type View = { all: boolean; folded: string[] }

declare module 'claude-code' {
  interface PluginState {
    agentree: { tree: Shaped<Tree>; view: Shaped<View> }
  }
}
