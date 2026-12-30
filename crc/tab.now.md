## app.rs @24,24
- 키와 마우스 입력을 탭 동작으로 바꾼다
- 탭을 바꿀 때 복사 모드와 선택을 저장하고 되살린다
- 창 크기에 맞춰 모든 탭의 크기를 바꾼다
- 떼어낸 탭을 새 창에서 연다

협력자: TabManager, Tab, MacWindow

## TabManager @348,24
- 탭 목록과 보고 있는 탭을 안다
- 탭을 추가하고 닫고 옮기고 전환한다
- 탭을 여러 창으로 나누고 다시 모은다
- 탭 바 제목과 마우스가 가리키는 탭을 계산한다
- 바를 뺀 터미널 행 수와 여백을 계산한다

협력자: Tab, ResponseTimer

## Tab @348,248
- 셸을 띄우고 io 스레드를 시작한다
- 화면 상태와 터미널 모드를 스레드와 나눠 갖는다
- 다시 그릴 창을 안다
- 복사 모드, 선택, 응답 시간을 보관한다

협력자: start_io_thread, TerminalState, growterm-pty, CopyMode, Selection, ResponseTimer

## start_io_thread @672,248
- PTY 출력을 읽고 필요하면 파일로 남긴다
- 화면 명령을 Grid에 적용한다
- 제어 시퀀스를 모드, 색, 클립보드에 반영한다
- 터미널 질의에 답한다
- 창에 다시 그리기와 셸 종료를 알린다

협력자: PtyReader, PtyResponder, VtParser, Grid, extract_terminal_controls, KittyKeyboardState, MacWindow

## TerminalState @672,472
- 화면, 파서, 색을 한 묶음으로 안다

협력자: Grid, VtParser, TerminalPalette

## extract_terminal_controls @996,24
- 같은 PTY 출력을 한 번 더 훑어 제어 시퀀스를 찾는다
- 잘린 시퀀스를 다음 읽기까지 남긴다

## VtParser @996,248
- PTY 출력을 화면 명령으로 해석한다

## KittyKeyboardState @996,472
- 기본 화면과 대체 화면의 키보드 플래그를 안다
- 플래그를 쌓고 꺼내고 바꾼다
