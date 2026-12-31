import type { EngineInterface } from 'claude-code'

import { installedPath } from './install'

/** 이 플러그인이 아는 `--embed` 형식의 버전 */
const PROTOCOL = 'embed 1'

type Located =
  | { kind: 'found'; bin: string }
  /** 있지만 이 플러그인과 형식이 맞지 않는다 */
  | { kind: 'mismatch'; version: string }
  | { kind: 'missing'; canInstall: boolean }

/** `--embed`에 답하는 형식의 버전. 없는 파일이면 undefined. 이전 버전에 바로 --embed를 주면 터미널에 TUI를 그려 버리므로 먼저 묻는다. */
async function version($: EngineInterface, bin: string): Promise<string | undefined> {
  const asked = await $.process.run([bin, '--embed', '--version']).catch(() => undefined)
  return asked?.stdout.trim()
}

/** 띄울 수 있는 agentree를 찾는다. 개발 중에는 AGENTREE_BIN만 본다. */
export async function locate($: EngineInterface): Promise<Located> {
  const custom = await $.env.get('AGENTREE_BIN')
  const installed = custom ? undefined : await installedPath($)
  let mismatch: string | undefined
  // 막 설치했으면 켜져 있던 Claude Code의 PATH에는 아직 없다
  for (const bin of custom ? [custom] : ['agentree', installed]) {
    const found = bin && (await version($, bin))
    if (!bin || !found) continue
    if (found.endsWith(PROTOCOL)) return { kind: 'found', bin }
    mismatch ??= found
  }
  if (mismatch) return { kind: 'mismatch', version: mismatch }
  return { kind: 'missing', canInstall: Boolean(installed) }
}
