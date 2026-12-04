; Agentree 설치 훅: CLI(agentree.exe)를 $INSTDIR\bin에 넣고, 그 폴더를 사용자 PATH에 넣고 뺀다.
; CLI는 Tauri 리소스로 넣지 않는다. 리소스는 컴파일할 때 파일이 있어야 해서 새로 받은 저장소의
; 개발 빌드가 막힌다. 이 파일은 번들할 때(beforeBundleCommand로 CLI를 빌드한 뒤) 읽히므로 그때 있으면 된다.
; PATH는 레지스트리 원문 그대로(%변수% 펼치지 않음) 다루고, 바꾼 뒤 설정 변경을 알려
; 새로 여는 터미널에 바로 반영되게 한다.

!define AGENTREE_PS `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = '$INSTDIR\bin'; $$k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment'); $$p = [string]$$k.GetValue('Path', '', 'DoNotExpandEnvironmentNames'); $$parts = @(($$p -split ';') | Where-Object { $$_ -and $$_ -ne $$d });`

!macro AGENTREE_NOTIFY_ENV
  SendMessage 0xFFFF 0x001A 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_POSTINSTALL
  SetOutPath "$INSTDIR\bin"
  File "${TAURIDIR}\..\..\target\release\agentree.exe"
  SetOutPath "$INSTDIR"
  nsExec::Exec `${AGENTREE_PS} $$k.SetValue('Path', (($$parts + $$d) -join ';'), 'ExpandString')"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\bin\agentree.exe"
  RMDir "$INSTDIR\bin"
  nsExec::Exec `${AGENTREE_PS} if ($$parts.Count) { $$k.SetValue('Path', ($$parts -join ';'), 'ExpandString') } else { $$k.DeleteValue('Path', $$false) }"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
!macroend
