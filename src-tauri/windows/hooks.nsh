; McAfee 같은 백신이 설치된 app.exe를 읽기 핸들로 쥐고 있으면, 설치 전 "앱 실행 중" 검사(Restart Manager)가
; 닫을 권한이 없다며 멈춘다("Insufficient permissions to close"). 그래도 이름 바꾸기는 되므로,
; 앱 안 업데이트(/UPDATE, 앱은 이미 스스로 종료함)일 때만 기존 exe를 옆으로 옮겨 검사를 통과시킨다.
; 설치 파일을 직접 실행하면 원래 검사(켜진 앱 닫기)를 그대로 거친다.

Var OldMainBinary

!macro NSIS_HOOK_PREINSTALL
  ${If} $UpdateMode = 1
    ; 지난번 것이 아직 백신에 잡혀 있어도 겹치지 않게 이름마다 시각을 붙인다.
    System::Call 'kernel32::GetTickCount() i .s'
    Pop $OldMainBinary
    StrCpy $OldMainBinary "$INSTDIR\${MAINBINARYNAME}.exe.$OldMainBinary.old"
    Rename "$INSTDIR\${MAINBINARYNAME}.exe" "$OldMainBinary"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; 백신이 아직 쥐고 있어 못 지우면 다음 재부팅 때 지운다.
  ${If} $OldMainBinary != ""
    Delete /REBOOTOK "$OldMainBinary"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; 업데이트 때 남은 옛 실행 파일
  Delete "$INSTDIR\${MAINBINARYNAME}.exe.*.old"
!macroend
