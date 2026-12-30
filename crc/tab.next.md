## app.rs @24,24
- 키와 마우스 입력을 탭 동작으로 바꾼다
- 탭을 바꿀 때 복사 모드와 선택을 저장하고 되살린다
- 창 크기에 맞춰 모든 탭의 크기를 바꾼다
- 떼어낸 탭을 새 창에서 연다

협력자: TabManager, TabBar, ContentLayout, Tab, MacWindow

## TabManager @348,24
- 탭 목록과 보고 있는 탭을 안다
- 탭을 추가하고 닫고 옮기고 전환한다
- 탭을 여러 창으로 나누고 다시 모은다

협력자: Tab

## TabBar @24,248
- 탭 바를 보일지 정한다
- 탭 제목을 만든다
- 마우스가 가리키는 탭과 닫기 버튼을 찾는다

협력자: TabManager, ResponseTimer

## ContentLayout @24,472
- 바를 뺀 터미널 행 수를 계산한다
- 내용이 시작하는 높이를 계산한다

협력자: TabBar

## Tab @349,247
- 셸을 띄우고 세션을 시작한다
- 다시 그릴 창을 안다
- 복사 모드, 선택, 응답 시간을 보관한다

협력자: TerminalSession, TerminalState, growterm-pty, CopyMode, Selection, ResponseTimer

## TerminalSession @672,248
- PTY 출력을 읽고 필요하면 파일로 남긴다
- 해석된 명령을 순서대로 상태에 넘긴다
- 상태가 만든 응답을 PTY에 보낸다
- 클립보드에 복사한다
- 창에 다시 그리기와 셸 종료를 알린다

협력자: PtyReader, PtyResponder, VtParser, TerminalState, MacWindow

## TerminalState @672,472
- 화면, 색, 터미널 모드를 안다
- 명령을 화면과 모드에 적용한다
- 터미널 질의의 응답을 만든다

협력자: Grid, TerminalPalette, KittyKeyboardState

## VtParser @996,248
- PTY 출력을 화면 명령과 제어 명령으로 한 번에 해석한다
- 잘린 시퀀스를 다음 읽기까지 남긴다

## KittyKeyboardState @996,472
- 기본 화면과 대체 화면의 키보드 플래그를 안다
- 플래그를 쌓고 꺼내고 바꾼다
