# 설치 프로그램이 고른 언어를 저장하는 매크로(AGENTREE_SAVE_LANGUAGE)를 임시 폴더에서 시험한다.
# 진짜 Agentree의 설치 폴더, 설정, 레지스트리는 건드리지 않는다.
#   powershell -File scripts/installer/language-test.ps1
param([string]$MakeNsis)
$ErrorActionPreference = 'Stop'

if (-not $MakeNsis) {
  # Tauri가 설치 파일을 처음 만들 때 받아 둔 것을 쓴다
  $MakeNsis = Get-ChildItem "$env:LOCALAPPDATA\tauri\NSIS*\makensis.exe" -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty FullName
}
if (-not $MakeNsis) {
  Write-Host 'makensis가 없습니다. 먼저 npm run tauri build --prefix desktop-ui 를 실행하세요'
  exit 1
}

$work = Join-Path ([IO.Path]::GetTempPath()) "agentree-language-test-$([guid]::NewGuid())"
$exe = Join-Path $work 'language-macro-test.exe'
$script:failed = 0

# $before가 있으면 그 내용의 파일을 먼저 둔다. $want가 $null이면 파일이 없어야 한다.
function Test-Case([string]$name, [string[]]$options, $before, $want) {
  $dir = Join-Path $work ([guid]::NewGuid())
  $file = Join-Path $dir 'language'
  if ($null -ne $before) {
    New-Item -ItemType Directory $dir | Out-Null
    [IO.File]::WriteAllText($file, $before)
  }
  $p = Start-Process $exe -ArgumentList (@("/OUT=`"$dir`"") + $options) -PassThru
  $null = $p.Handle  # 잡아 두지 않으면 끝난 뒤 ExitCode가 빈다
  if (-not $p.WaitForExit(20000)) {
    $p.Kill()
    $got = '(20초 안에 끝나지 않음)'
  } elseif ($p.ExitCode -ne 0) {
    $got = "(종료 코드 $($p.ExitCode))"
  } elseif (Test-Path $file) {
    # 바이트 그대로 비교해 BOM이나 UTF-16이 섞이면 잡는다
    $got = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file))
  } else {
    $got = $null
  }
  if ($got -ceq $want) {
    Write-Host "ok   $name"
  } else {
    Write-Host "FAIL $name : 기대 $(ConvertTo-Json $want), 실제 $(ConvertTo-Json $got)"
    $script:failed++
  }
}

try {
  New-Item -ItemType Directory $work | Out-Null
  & $MakeNsis /V2 /WX /INPUTCHARSET UTF8 "/DOUTFILE=$exe" (Join-Path $PSScriptRoot 'language-test.nsi')
  if ($LASTEXITCODE -ne 0) {
    Write-Host 'FAIL 시험 프로그램을 만들지 못했습니다'
    exit 1
  }

  # 앱이 저장하는 것과 같은 모양: 코드 한 줄
  $codes = [ordered]@{
    1042 = 'ko'; 1033 = 'en'; 1041 = 'ja'; 2052 = 'zh-CN'
    1034 = 'es'; 3082 = 'es'; 1036 = 'fr'; 1031 = 'de'
  }
  foreach ($id in $codes.Keys) {
    Test-Case "새 설치 $id" @("/ID=$id") $null "$($codes[[object]$id])`n"
  }
  Test-Case '고른 언어가 예전 파일을 덮어쓴다' @('/ID=1042') "zh-CN`n" "ko`n"
  Test-Case '모르는 언어는 쓰지 않는다' @('/ID=1040') $null $null
  Test-Case '모르는 언어는 있던 파일을 두고 간다' @('/ID=1040') "ja`n" "ja`n"
  Test-Case '/UPDATE는 있던 파일을 그대로 둔다' @('/ID=1033', '/UPDATE') "ja`n" "ja`n"
  Test-Case '/UPDATE는 파일을 만들지 않는다' @('/ID=1033', '/UPDATE') $null $null
  Test-Case '레지스트리 1033이면 쓰지 않는다' @('/ID=1033', '/REG=1033') $null $null
  Test-Case '레지스트리 1033이면 있던 파일을 둔다' @('/ID=1033', '/REG=1033') "ja`n" "ja`n"
  Test-Case '조용한 설치는 쓰지 않는다' @('/ID=1033', '/KEEPSILENT') $null $null
  Test-Case '조용한 설치는 있던 파일을 둔다' @('/ID=1033', '/KEEPSILENT') "ja`n" "ja`n"
} finally {
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($script:failed) {
  Write-Host "$($script:failed)개 실패"
  exit 1
}
Write-Host '모두 통과'
