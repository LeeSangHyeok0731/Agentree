import type { EngineInterface } from 'claude-code'

const LATEST = 'https://api.github.com/repos/LeeSangHyeok0731/Agentree/releases/latest'
const FILES = 'https://github.com/LeeSangHyeok0731/Agentree/releases/download/'

/**
 * 받은 파일이 Release에 올린 것과 같을 때만 조용히(/S) 설치한다. 사이트에서 받는 설치 파일과 같은 것이다.
 * PowerShell 7에서 켠 Claude Code에서는 5.1의 명령(Get-FileHash 등)을 못 찾을 수 있어 .NET만 쓴다.
 */
export const SCRIPT = `
$ErrorActionPreference = 'Stop'
$dir = [IO.Path]::Combine([IO.Path]::GetTempPath(), 'agentree-' + [Guid]::NewGuid().ToString('N'))
$code = 0
try {
  [Console]::OutputEncoding = [Text.Encoding]::UTF8
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072
  [void][IO.Directory]::CreateDirectory($dir)
  $file = [IO.Path]::Combine($dir, 'Agentree-setup.exe')
  [Net.WebClient]::new().DownloadFile($env:AGENTREE_SETUP_URL, $file)
  $hash = [Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($file))
  if ([BitConverter]::ToString($hash).Replace('-', '') -ne $env:AGENTREE_SETUP_SHA256) { throw 'SHA-256 mismatch' }
  $setup = [Diagnostics.Process]::Start($file, '/S')
  $setup.WaitForExit()
  if ($setup.ExitCode -ne 0) { throw ('setup exit code ' + $setup.ExitCode) }
} catch {
  [Console]::Error.WriteLine($_.Exception.GetBaseException().Message)
  $code = 1
} finally {
  if ([IO.Directory]::Exists($dir)) { try { [IO.Directory]::Delete($dir, $true) } catch {} }
}
exit $code
`

type Asset = { name: string; digest?: string | null; browser_download_url: string }

/** Release 정보에서 Windows 설치 파일의 주소와 SHA-256. 믿을 수 없는 값이면 undefined. */
export function pickSetup(release: { assets?: Asset[] }): { url: string; sha256: string } | undefined {
  const asset = release.assets?.find(a => a.name.endsWith('_x64-setup.exe'))
  const sha256 = asset?.digest?.match(/^sha256:([0-9a-f]{64})$/)?.[1]
  if (!asset || !sha256 || !asset.browser_download_url.startsWith(FILES)) return undefined
  return { url: asset.browser_download_url, sha256 }
}

/** 설치 파일이 agentree를 두는 곳. Windows가 아니면 undefined. */
export async function installedPath($: EngineInterface): Promise<string | undefined> {
  if ((await $.env.get('OS')) !== 'Windows_NT') return undefined
  const local = await $.env.get('LOCALAPPDATA')
  return local && `${local}\\Agentree\\bin\\agentree.exe`
}

/** 최신 Release를 받아 설치한다. 실패하면 이유를 던진다. */
export async function install($: EngineInterface) {
  const headers = { accept: 'application/vnd.github+json', 'user-agent': 'agentree-plugin' }
  const answer = await $.http.fetch(LATEST, { headers })
  if (!answer.ok) throw new Error(`GitHub ${answer.status}`)
  const setup = pickSetup(JSON.parse(answer.text))
  if (!setup) throw new Error('no setup file in the latest release')
  const system = (await $.env.get('SystemRoot')) || 'C:\\Windows'
  const powershell = `${system}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe`
  const done = await $.process.run([powershell, '-NoProfile', '-NonInteractive', '-Command', SCRIPT], {
    env: { AGENTREE_SETUP_URL: setup.url, AGENTREE_SETUP_SHA256: setup.sha256 },
    timeoutMs: 600_000,
  })
  if (done.exitCode !== 0) throw new Error(done.stderr.trim().slice(0, 300) || `exit code ${done.exitCode}`)
}
