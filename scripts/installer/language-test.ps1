# 설치 프로그램의 언어 매크로(AGENTREE_SAVE_LANGUAGE, AGENTREE_SAVE_SILENT_LANGUAGE,
# AGENTREE_DELETE_LANGUAGE)를 시험한다.
# 임시 폴더와 HKCU\Software 아래 임시 키 하나만 쓰고 끝나면 지운다. 진짜 Agentree의 설치 폴더, 설정,
# 레지스트리는 건드리지 않는다.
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
$key = "Software\language-macro-test-$([guid]::NewGuid())"
$hkcu = [Microsoft.Win32.Registry]::CurrentUser
$script:failed = 0

function Show($file, $reg) {
  "파일 $(ConvertTo-Json $file), 레지스트리 $(ConvertTo-Json $reg)"
}

# 시험 프로그램을 $dir에 대해 돌린다. 문제가 있을 때만 그 내용을 돌려준다.
function Invoke-Macro([string]$dir, [string[]]$options) {
  $p = Start-Process $exe -ArgumentList (@("/OUT=`"$dir`"", "/KEY=$key") + $options) -PassThru
  $null = $p.Handle  # 잡아 두지 않으면 끝난 뒤 ExitCode가 빈다
  if (-not $p.WaitForExit(20000)) {
    $p.Kill()
    '(20초 안에 끝나지 않음)'
  } elseif ($p.ExitCode -ne 0) {
    "(종료 코드 $($p.ExitCode))"
  }
}

# $before가 있으면 그 내용의 파일을 먼저 둔다. $want가 $null이면 파일이 없어야 한다.
# $regBefore와 $regWant는 레지스트리의 Installer Language 값에 대해 같은 뜻이다.
function Test-Case([string]$name, [string[]]$options, $before, $want, $regBefore, $regWant) {
  $dir = Join-Path $work ([guid]::NewGuid())
  $file = Join-Path $dir 'language'
  if ($null -ne $before) {
    New-Item -ItemType Directory $dir | Out-Null
    [IO.File]::WriteAllText($file, $before)
  }
  $hkcu.DeleteSubKeyTree($key, $false)
  if ($null -ne $regBefore) {
    $k = $hkcu.CreateSubKey($key)
    $k.SetValue('Installer Language', $regBefore)
    $k.Close()
  }
  $problem = Invoke-Macro $dir $options
  if ($problem) {
    $got = $problem
  } elseif (Test-Path $file) {
    # 바이트 그대로 비교해 BOM이나 UTF-16이 섞이면 잡는다
    $got = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($file))
  } else {
    $got = $null
  }
  $regGot = $null
  $k = $hkcu.OpenSubKey($key)
  if ($k) {
    $regGot = $k.GetValue('Installer Language')
    $k.Close()
  }
  if ($got -ceq $want -and $regGot -ceq $regWant) {
    Write-Host "ok   $name"
  } else {
    Write-Host "FAIL $name : 기대 $(Show $want $regWant) / 실제 $(Show $got $regGot)"
    $script:failed++
  }
}

# language와 $others를 둔 폴더에서 제거 매크로를 돌리고 남은 것을 견준다. $want가 $null이면 폴더도 없어야 한다.
function Test-Remove([string]$name, [string[]]$options, [string[]]$others, $want) {
  $dir = Join-Path $work ([guid]::NewGuid())
  New-Item -ItemType Directory $dir | Out-Null
  foreach ($f in @('language') + $others) {
    [IO.File]::WriteAllText((Join-Path $dir $f), "ja`n")
  }
  $got = Invoke-Macro $dir (@('/REMOVE') + $options)
  if (-not $got -and (Test-Path $dir)) {
    $got = "폴더: $((Get-ChildItem $dir | Sort-Object Name).Name -join ' ')"
  }
  if ($got -ceq $want) {
    Write-Host "ok   $name"
  } else {
    Write-Host "FAIL $name : 기대 $(ConvertTo-Json $want) / 실제 $(ConvertTo-Json $got)"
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
  # 조용한 설치: 파일은 쓰지 않고, 다음 업데이트가 언어를 묻지 않도록 비어 있는 레지스트리만 채운다
  Test-Case '조용한 설치는 레지스트리만 채운다' @('/ID=1042', '/KEEPSILENT') $null $null $null '1042'
  Test-Case '조용한 설치는 있던 파일을 둔다' @('/ID=1033', '/KEEPSILENT') "ja`n" "ja`n" $null '1033'
  Test-Case '조용한 설치는 빈 레지스트리 값도 채운다' @('/ID=1042', '/KEEPSILENT') $null $null '' '1042'
  Test-Case '조용한 설치는 있던 레지스트리 값을 둔다' @('/ID=1042', '/REG=1033', '/KEEPSILENT') $null $null '1033' '1033'
  Test-Case '보통 설치는 있던 레지스트리 값을 둔다' @('/ID=1042', '/REG=1033') $null $null '1033' '1033'

  Test-Remove '제거: 앱 데이터를 지우면 파일과 빈 폴더를 지운다' @('/DELETEAPPDATA') @() $null
  Test-Remove '제거: 다른 파일이 있으면 그 파일과 폴더는 둔다' @('/DELETEAPPDATA') @('other') '폴더: other'
  Test-Remove '제거: 앱 데이터를 두면 파일도 둔다' @() @() '폴더: language'
  Test-Remove '제거: /UPDATE는 앱 데이터를 골랐어도 둔다' @('/DELETEAPPDATA', '/UPDATE') @() '폴더: language'
} finally {
  $hkcu.DeleteSubKeyTree($key, $false)
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($script:failed) {
  Write-Host "$($script:failed)개 실패"
  exit 1
}
Write-Host '모두 통과'
