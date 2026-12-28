; installer-hooks.nsh의 AGENTREE_SAVE_LANGUAGE만 임시 폴더에 실행하는 시험용 프로그램. language-test.ps1이 부른다.
; 아무것도 설치하지 않고 레지스트리를 읽거나 쓰지 않는다. 진짜 설치 프로그램에서 Tauri 템플릿과
; 언어 창이 정하는 값($LANGUAGE, $UpdateMode, $mui.LangDLL.RegistryLanguage)은 인자로 받는다.
;   /OUT=폴더  /ID=언어 번호  /REG=시작할 때 읽은 레지스트리 값  /UPDATE  /KEEPSILENT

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
Var Args
Var Out

Function .onInit
  ${GetParameters} $Args
  ${GetOptions} $Args "/OUT=" $Out
  ${GetOptions} $Args "/ID=" $LANGUAGE
  ${GetOptions} $Args "/REG=" $mui.LangDLL.RegistryLanguage
  ${GetOptions} $Args "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  ; 시험 프로그램은 늘 조용히 켜진다. 창은 .onInit이 끝나야 뜨므로, 그 안에서만 보통 설치로
  ; 바꿔 두면 매크로의 ${Silent} 조건을 고치지 않고 창 없이 시험할 수 있다.
  ClearErrors
  ${GetOptions} $Args "/KEEPSILENT" $0
  ${If} ${Errors}
    SetSilent normal
  ${EndIf}
  !insertmacro AGENTREE_SAVE_LANGUAGE "$Out"
  SetSilent silent
  SetErrorLevel 0
  Quit
FunctionEnd

Section
SectionEnd
