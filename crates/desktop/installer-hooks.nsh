; Agentree 설치 훅: CLI(agentree.exe)를 $INSTDIR\bin에 넣고, 그 폴더를 사용자 PATH에 넣고 뺀다.
; CLI는 Tauri 리소스로 넣지 않는다. 리소스는 컴파일할 때 파일이 있어야 해서 새로 받은 저장소의
; 개발 빌드가 막힌다. 이 파일은 번들할 때(beforeBundleCommand로 CLI를 빌드한 뒤) 읽히므로 그때 있으면 된다.
; PATH는 레지스트리 원문 그대로(%변수% 펼치지 않음) 다루고, 바꾼 뒤 설정 변경을 알려
; 새로 여는 터미널에 바로 반영되게 한다.
; 처음 설치할 때 언어 창에서 고른 언어도 앱과 TUI가 읽는 설정 파일에 저장한다.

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

; 언어 창에서 고른 언어를 앱과 TUI가 함께 읽는 DIR\language에 저장한다. 창이 실제로 떴을 때만 쓴다.
; 업데이트(/UPDATE)와 조용한 설치(/S)는 묻지 않으므로 건너뛴다. 시작할 때 읽은 레지스트리 값이
; 있어도 창이 뜨지 않는다. 0.13.1까지는 아무도 고르지 않은 영어(1033)를 거기에 적어 두었으므로
; 그 값을 사용자의 선택으로 보면 안 된다. 저장하지 못해도 설치는 계속하고, 앱은 컴퓨터의 언어를 따른다.
!macro AGENTREE_SAVE_LANGUAGE DIR
  ${If} $UpdateMode <> 1
  ${AndIf} $mui.LangDLL.RegistryLanguage == ""
  ${AndIfNot} ${Silent}
    Push $R8
    Push $R9
    ${Select} $LANGUAGE
      ${Case} 1042
        StrCpy $R8 "ko"
      ${Case} 1033
        StrCpy $R8 "en"
      ${Case} 1041
        StrCpy $R8 "ja"
      ${Case} 2052
        StrCpy $R8 "zh-CN"
      ${Case2} 1034 3082
        StrCpy $R8 "es"
      ${Case} 1036
        StrCpy $R8 "fr"
      ${Case} 1031
        StrCpy $R8 "de"
      ${CaseElse}
        StrCpy $R8 ""
    ${EndSelect}
    ${If} $R8 != ""
      CreateDirectory "${DIR}"
      ClearErrors
      FileOpen $R9 "${DIR}\language" w
      ${IfNot} ${Errors}
        ; FileWrite는 BOM 없는 ANSI로 쓴다. 코드는 모두 ASCII다
        FileWrite $R9 "$R8$\n"
        FileClose $R9
      ${EndIf}
      ClearErrors
    ${EndIf}
    Pop $R9
    Pop $R8
  ${EndIf}
!macroend

; 템플릿은 설치 화면이 끝날 때 언어를 레지스트리에 적으므로, 화면이 없는 조용한 설치(/S) 뒤에는 값이 빈다.
; 그러면 다음 업데이트(/P /UPDATE)가 언어 창을 띄우고 멈춘다. 비어 있을 때만 설치에 쓴 언어로 채운다.
; 사용자가 고른 것은 아니므로 위의 language 파일은 쓰지 않는다.
!macro AGENTREE_SAVE_SILENT_LANGUAGE ROOT KEY NAME
  ${If} ${Silent}
    Push $R9
    ReadRegStr $R9 ${ROOT} "${KEY}" "${NAME}"
    ${If} $R9 == ""
      WriteRegStr ${ROOT} "${KEY}" "${NAME}" $LANGUAGE
    ${EndIf}
    ClearErrors
    Pop $R9
  ${EndIf}
!macroend

; 제거할 때 "앱 데이터 지우기"를 골랐으면 고른 언어도 지운다. 템플릿이 지우는 앱 데이터는 다른 폴더라
; 여기서 따로 지운다. 업데이트 중의 제거에서는 두고, 폴더에 다른 파일이 있으면 폴더도 둔다.
!macro AGENTREE_DELETE_LANGUAGE DIR
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    Delete "${DIR}\language"
    RMDir "${DIR}"
    ClearErrors
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro AGENTREE_INSTALL_CLI "${TAURIDIR}\..\..\target\release\agentree.exe"
  SetOutPath "$INSTDIR"
  nsExec::Exec `${AGENTREE_PS} $$k.SetValue('Path', (($$parts + $$d) -join ';'), 'ExpandString')"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
  !insertmacro AGENTREE_SAVE_LANGUAGE "$APPDATA\Agentree"
  !insertmacro AGENTREE_SAVE_SILENT_LANGUAGE "${MUI_LANGDLL_REGISTRY_ROOT}" "${MUI_LANGDLL_REGISTRY_KEY}" "${MUI_LANGDLL_REGISTRY_VALUENAME}"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\bin\agentree.exe"
  Delete "$INSTDIR\bin\agentree.exe.old*"
  RMDir "$INSTDIR\bin"
  nsExec::Exec `${AGENTREE_PS} if ($$parts.Count) { $$k.SetValue('Path', ($$parts -join ';'), 'ExpandString') } else { $$k.DeleteValue('Path', $$false) }"`
  Pop $0
  !insertmacro AGENTREE_NOTIFY_ENV
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro AGENTREE_DELETE_LANGUAGE "$APPDATA\Agentree"
!macroend
