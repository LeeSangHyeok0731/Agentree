import { atom, read, update } from 'claude-code'
import type { EngineInterface } from 'claude-code'

import type { PluginUpdate } from '../types'
import { texts } from './texts'

const COMPARE = 'https://api.github.com/repos/LeeSangHyeok0731/Agentree/compare/'
/** agentree가 새 버전을 확인하는 주기와 같다 */
const CHECK_EVERY = 6 * 60 * 60_000
/** 이미 최신이라고 보여주는 시간 */
const LATEST_SHOWN = 5000

const status = atom({ plugin: 'agentree', key: 'update' } as const, null)

let isWatching = false
let isUpdating = false

type Installed = { marketplace: string; name: string; version: string }

/**
 * 설치된 플러그인의 폴더(`…/<마켓플레이스>/<이름>/<커밋>`)로 알아낸 자기 버전.
 * 개발 중(`--plugin-dir`)처럼 다른 폴더에서 켰으면 undefined.
 */
export function installed(root: string): Installed | undefined {
  const [marketplace, name, version] = root.split(/[\\/]/).filter(Boolean).slice(-3)
  if (!marketplace || !name || !version || !/^[0-9a-f]{12}$/.test(version)) return undefined
  return { marketplace, name, version }
}

/** 그 사이 바뀐 파일 중에 플러그인이 쓰는 것이 있는지. 문서나 테스트만 바뀌었으면 알리지 않는다. */
export function changesPlugin(compared: { files?: { filename: string }[] }): boolean {
  const files = compared.files ?? []
  // GitHub은 300개까지만 알려 준다
  return files.length >= 300 || files.some(f => /^plugin\/(hooks|\.claude-plugin)\//.test(f.filename))
}

/** 지금 켜져 있는 버전에 대한 업데이트 상태. 다시 불러오기 전 버전의 것이면 null. */
export async function pluginUpdate($: EngineInterface): Promise<PluginUpdate> {
  const now = await read($, status)
  return now && now.from === installed($.plugin.root)?.version ? now : null
}

type Step = NonNullable<PluginUpdate>['step']

/** 그리는 중에 언어를 찾느라 기다리지 않게 문구까지 적어 둔다. */
async function tell($: EngineInterface, from: string, step: Step, reason = '') {
  const t = await texts($)
  const text = step === 'failed' ? t.updateFailed(reason) : t[step]
  await update($, status, () => ({ from, step, text }))
}

/** 스스로 확인하지 않게 했는지. 뒤의 셋은 Claude Code가 자동 업데이트를 끄는 데 쓴다. */
async function isTurnedOff($: EngineInterface): Promise<boolean> {
  return Boolean(
    (await $.env.get('AGENTREE_NO_UPDATE')) ||
      (await $.env.get('DISABLE_UPDATES')) ||
      (await $.env.get('DISABLE_AUTOUPDATER')) ||
      (await $.env.get('CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC')),
  )
}

async function check($: EngineInterface, version: string) {
  if (await isTurnedOff($)) return
  const headers = { accept: 'application/vnd.github+json', 'user-agent': 'agentree-plugin' }
  const answer = await $.http.fetch(`${COMPARE}${version}...main?per_page=1`, { headers })
  if (!answer.ok || isUpdating || !changesPlugin(JSON.parse(answer.text))) return
  await tell($, version, 'available')
}

/** 켜 둔 동안 새 버전이 나왔는지 주기마다 확인한다. 확인하지 못하면 조용히 넘어간다. */
export function watchUpdate($: EngineInterface) {
  const own = installed($.plugin.root)
  if (isWatching || !own) return
  isWatching = true
  const look = () => void check($, own.version).catch(() => {})
  look()
  $.clock.every(CHECK_EVERY, look)
}

/** 새 버전을 설치하고 다시 불러온다. 다시 불러오면 이 모듈은 새 버전으로 바뀌고, 열려 있던 패널은 이어진다. */
export async function updatePlugin($: EngineInterface) {
  const own = installed($.plugin.root)
  if (isUpdating || !own) return
  isUpdating = true
  const from = own.version
  try {
    await tell($, from, 'updating')
    if (!(await download($, own))) {
      await tell($, from, 'latest')
      $.clock.after(LATEST_SHOWN, () => void update($, status, now => (now?.step === 'latest' ? null : now)))
      return
    }
  } catch (e) {
    const reason = e instanceof Error ? e.message : String(e)
    await tell($, from, 'failed', reason)
    return
  } finally {
    isUpdating = false
  }
  // 바로 다시 불러오지 못하면 이 안내가 남는다
  await tell($, from, 'reload')
  await $.command.run({ command: 'reload-plugins' }).catch(() => {})
}

/** 새 버전을 받아 둔다. 이미 이 버전이 최신이면 false. */
async function download($: EngineInterface, { marketplace, name, version }: Installed): Promise<boolean> {
  const claude = (await $.env.get('CLAUDE_CODE_EXECPATH')) || 'claude'
  const run = async (...args: string[]) => {
    const done = await $.process.run([claude, 'plugin', ...args], { timeoutMs: 120_000 })
    if (done.exitCode === 0) return done.stdout
    throw new Error(done.stderr.trim().slice(0, 300) || `exit code ${done.exitCode}`)
  }
  // plugin update는 목록을 새로 받지 않아, 이것이 없으면 이미 최신이라고 한다
  await run('marketplace', 'update', marketplace)
  const result = JSON.parse((await run('update', `${name}@${marketplace}`, '--json')).trim().split('\n')[0] ?? '')
  return result.newVersion !== version
}
