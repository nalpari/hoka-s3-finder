; McAfee 같은 백신이 설치된 app.exe를 읽기 핸들로 쥐고 있으면, 설치 전 "앱 실행 중" 검사(Restart Manager)가
; 닫을 권한이 없다며 멈춘다("Insufficient permissions to close"). 그래도 이름 바꾸기는 되므로,
; 앱 안 업데이트(/UPDATE, 앱은 이미 스스로 종료함)일 때만 기존 exe를 옆으로 옮겨 검사를 통과시킨다.
; 설치 파일을 직접 실행하면 원래 검사(켜진 앱 닫기)를 그대로 거친다.
; 이 파일은 템플릿 위쪽에서 include되어 MAINBINARYNAME이 아직 없으므로, 함수에서는 변수만 쓴다.

Var MainBinary    ; 원래 실행 파일 경로
Var OldMainBinary ; 옮겨 둔 경로(옮기지 않았으면 빈 값)

!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
    StrCpy $MainBinary "$INSTDIR\${MAINBINARYNAME}.exe"
    ; 사용자별 설치는 재부팅 삭제 예약을 못 하므로, 지난 업데이트에서 못 지운 것도 여기서 정리한다.
    Delete "$INSTDIR\${MAINBINARYNAME}.exe.*.old"
    ; 지난번 것이 아직 백신에 잡혀 있어도 겹치지 않게 이름마다 시각을 붙인다.
    System::Call 'kernel32::GetTickCount() i .s'
    Pop $OldMainBinary
    StrCpy $OldMainBinary "$INSTDIR\${MAINBINARYNAME}.exe.$OldMainBinary.old"
    ClearErrors
    Rename "$MainBinary" "$OldMainBinary"
    ${If} ${Errors}
      StrCpy $OldMainBinary ""
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; 백신이 아직 쥐고 있어 못 지운 것은 다음 업데이트 때 지운다.
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.*.old"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.*.old"
!macroend

; 새 실행 파일을 쓰지 못하고 설치가 실패하면, 옮겨 둔 기존 실행 파일을 되돌린다.
Function .onInstFailed
  ${If} $OldMainBinary != ""
    Delete "$MainBinary"
    Rename "$OldMainBinary" "$MainBinary"
  ${EndIf}
FunctionEnd
