; installer-hooks.nsh의 언어 매크로만 임시 폴더와 임시 레지스트리 키에 실행하는 시험용 프로그램.
; language-test.ps1이 부르고, 키도 그쪽에서 지운다. 아무것도 설치하지 않는다. 진짜 설치 프로그램에서
; Tauri 템플릿과 언어 창이 정하는 값($LANGUAGE, $UpdateMode, $mui.LangDLL.RegistryLanguage,
; $DeleteAppDataCheckboxState)은 인자로 받는다.
;   /OUT=폴더  /KEY=임시 키  /ID=언어 번호  /REG=시작할 때 읽은 레지스트리 값  /UPDATE  /KEEPSILENT
;   /REMOVE(제거할 때의 매크로를 실행)  /DELETEAPPDATA(앱 데이터 지우기를 고름)

Unicode true
!include LogicLib.nsh
!include FileFunc.nsh
!include "..\..\crates\desktop\installer-hooks.nsh"

Name "Language macro test"
OutFile "${OUTFILE}"
RequestExecutionLevel user
SilentInstall silent

Var UpdateMode
Var mui.LangDLL.RegistryLanguage
Var DeleteAppDataCheckboxState
Var Args
Var Out
Var Key

Function .onInit
  ${GetParameters} $Args
  ${GetOptions} $Args "/OUT=" $Out
  ; 임시 키가 아니면 아무것도 하지 않는다
  ${GetOptions} $Args "/KEY=" $Key
  StrCpy $0 $Key 29
  ${If} $0 != "Software\language-macro-test-"
    SetErrorLevel 3
    Quit
  ${EndIf}
  ${GetOptions} $Args "/ID=" $LANGUAGE
  ${GetOptions} $Args "/REG=" $mui.LangDLL.RegistryLanguage
  ${GetOptions} $Args "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  ${GetOptions} $Args "/DELETEAPPDATA" $DeleteAppDataCheckboxState
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}

  ClearErrors
  ${GetOptions} $Args "/REMOVE" $0
  ${IfNot} ${Errors}
    !insertmacro AGENTREE_DELETE_LANGUAGE "$Out"
    SetErrorLevel 0
    Quit
  ${EndIf}

  ; 시험 프로그램은 늘 조용히 켜진다. 창은 .onInit이 끝나야 뜨므로, 그 안에서만 보통 설치로
  ; 바꿔 두면 매크로의 ${Silent} 조건을 고치지 않고 창 없이 시험할 수 있다.
  ClearErrors
  ${GetOptions} $Args "/KEEPSILENT" $0
  ${If} ${Errors}
    SetSilent normal
  ${EndIf}
  !insertmacro AGENTREE_SAVE_LANGUAGE "$Out"
  !insertmacro AGENTREE_SAVE_SILENT_LANGUAGE HKCU "$Key" "Installer Language"
  SetSilent silent
  SetErrorLevel 0
  Quit
FunctionEnd

Section
SectionEnd
