; Agentree 설치 훅: CLI(agentree.exe)를 $INSTDIR\bin에 넣고, 그 폴더를 사용자 PATH에 넣고 뺀다.
; CLI는 Tauri 리소스로 넣지 않는다. 리소스는 컴파일할 때 파일이 있어야 해서 새로 받은 저장소의
; 개발 빌드가 막힌다. 이 파일은 번들할 때(beforeBundleCommand로 CLI를 빌드한 뒤) 읽히므로 그때 있으면 된다.
; PATH는 레지스트리 원문 그대로(%변수% 펼치지 않음) 다루고, 바꾼 뒤 설정 변경을 알려
; 새로 여는 터미널에 바로 반영되게 한다.

!define AGENTREE_PS `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = '$INSTDIR\bin'; $$k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment'); $$p = [string]$$k.GetValue('Path', '', 'DoNotExpandEnvironmentNames'); $$parts = @(($$p -split ';') | Where-Object { $$_ -and $$_ -ne $$d });`

!macro AGENTREE_NOTIFY_ENV
  SendMessage 0xFFFF 0x001A 0 "STR:Environment" /TIMEOUT=5000
!macroend

; 실행 중인 exe는 덮어쓸 수 없지만(설치가 조용히 건너뛰어 옛 CLI가 남는다) 이름은 바꿀 수 있다.
; 그래서 기존 파일을 .old로 비켜 두고 새 파일을 넣는다. .old도 아직 실행 중이라 못 지우면
; (TUI가 업데이트 뒤 다시 시작하면 원래 프로세스가 자식이 끝날 때까지 남는다) .old1~.old9 중
; 빈 이름을 쓴다. 남은 .old*는 실행 중이 아니면 바로 지우고, 아니면 다음 설치나 제거 때 지운다.
!macro AGENTREE_INSTALL_CLI SRC
  Push $R8
  Push $R9
  SetOutPath "$INSTDIR\bin"
  Delete "$INSTDIR\bin\agentree.exe.old*"
  IfFileExists "$INSTDIR\bin\agentree.exe" 0 agentree_cli_copy
  StrCpy $R9 0
  agentree_cli_try:
    StrCpy $R8 "$INSTDIR\bin\agentree.exe.old"
    StrCmp $R9 0 +2
      StrCpy $R8 "$INSTDIR\bin\agentree.exe.old$R9"
    ClearErrors
    Rename "$INSTDIR\bin\agentree.exe" "$R8"
    IfErrors 0 agentree_cli_copy
    IntOp $R9 $R9 + 1
    IntCmp $R9 10 agentree_cli_copy agentree_cli_try agentree_cli_copy
  agentree_cli_copy:
  File "${SRC}"
  Delete "$INSTDIR\bin\agentree.exe.old*"
  Pop $R9
  Pop $R8
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro AGENTREE_INSTALL_CLI "${TAURIDIR}\..\..\target\release\agentree.exe"
  SetOutPath "$INSTDIR"
  nsExec::Exec `${AGENTREE_PS} $$k.SetValue('Path', (($$parts + $$d) -join ';'), 'ExpandString')"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\bin\agentree.exe"
  Delete "$INSTDIR\bin\agentree.exe.old*"
  RMDir "$INSTDIR\bin"
  nsExec::Exec `${AGENTREE_PS} if ($$parts.Count) { $$k.SetValue('Path', ($$parts -join ';'), 'ExpandString') } else { $$k.DeleteValue('Path', $$false) }"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
!macroend
