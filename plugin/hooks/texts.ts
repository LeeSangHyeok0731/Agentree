import type { EngineInterface } from 'claude-code'

const RELEASES = 'https://github.com/LeeSangHyeok0731/Agentree/releases'

const ko = {
  command: '세션과 서브에이전트 트리를 옆에 띄우거나 닫습니다 (full: 전체 화면, update: 플러그인 업데이트)',
  waiting: '입력을 기다리는 세션이 있습니다',
  terminalOnly: '터미널에서 열어 주세요.',
  stopped: (reason: string) => `agentree가 멈췄습니다. ${reason}`,
  mismatch: (version: string) =>
    `설치된 버전(${version})과 플러그인이 맞지 않습니다. 둘 다 최신으로 업데이트해 주세요: ${RELEASES}`,
  missing: `agentree 명령을 찾지 못했습니다. 설치한 뒤 Claude Code를 다시 켜 주세요: ${RELEASES}`,
  offer: 'Agentree가 아직 설치되어 있지 않습니다. GitHub에서 받아 데스크톱 앱과 agentree 명령을 함께 설치합니다.',
  install: '설치',
  installing: '설치하는 중… 끝나면 여기에 바로 열립니다.',
  failed: (reason: string) => `설치하지 못했습니다: ${reason}\n직접 설치하려면: ${RELEASES}`,
  retry: '다시 시도',
  available: '플러그인 새 버전 · 눌러서 업데이트 (/agentree update)',
  updating: '플러그인을 업데이트하는 중…',
  reload: '플러그인 업데이트됨 · /reload-plugins를 입력하면 바뀝니다',
  updateFailed: (reason: string) => `플러그인 업데이트 실패 · 눌러서 다시 시도: ${reason}`,
  latest: '플러그인은 이미 최신 버전입니다.',
}

const en: typeof ko = {
  command: 'Open or close the session and subagent tree beside the chat (full: whole window, update: update the plugin)',
  waiting: 'A session is waiting for your input',
  terminalOnly: 'Open this in a terminal.',
  stopped: reason => `agentree stopped. ${reason}`,
  mismatch: version =>
    `The installed version (${version}) does not match this plugin. Update both to the latest: ${RELEASES}`,
  missing: `The agentree command was not found. Install it, then restart Claude Code: ${RELEASES}`,
  offer: 'Agentree is not installed yet. This downloads it from GitHub and installs the desktop app and the agentree command.',
  install: 'Install',
  installing: 'Installing… It will open here when done.',
  failed: reason => `Could not install: ${reason}\nTo install it yourself: ${RELEASES}`,
  retry: 'Try again',
  available: 'New plugin version · click to update (/agentree update)',
  updating: 'Updating the plugin…',
  reload: 'Plugin updated · run /reload-plugins to switch to it',
  updateFailed: reason => `Plugin update failed · click to retry: ${reason}`,
  latest: 'The plugin is already up to date.',
}

const DISPLAY_LANGUAGE = [
  ['HKCU\\Control Panel\\Desktop', 'PreferredUILanguages'],
  ['HKCU\\Control Panel\\Desktop\\MuiCached', 'MachinePreferredUILanguages'],
] as const

/** agentree에서 고른 언어. 고른 적이 없으면 컴퓨터의 언어. */
async function language($: EngineInterface): Promise<string> {
  const appData = await $.env.get('APPDATA')
  if (appData) {
    const saved = await $.fs.read(`${appData}/Agentree/language`).catch(() => '')
    if (saved.trim()) return saved
  }
  if (!appData) return (await $.env.get('LC_ALL')) || (await $.env.get('LANG')) || ''
  // Windows에서는 agentree처럼 LANG이 아니라 표시 언어를 본다. 사용자가 고른 것이 없으면 설치된 언어다.
  for (const [key, name] of DISPLAY_LANGUAGE) {
    const asked = await $.process.run(['reg', 'query', key, '/v', name]).catch(() => undefined)
    const found = asked?.stdout.match(/REG_(?:MULTI_)?SZ\s+(\S+)/)?.[1]
    if (found) return found
  }
  return ''
}

/** 안내 문구. 한국어가 아니면 영어로 보여준다. */
export async function texts($: EngineInterface) {
  return /^\W*ko/i.test(await language($)) ? ko : en
}
