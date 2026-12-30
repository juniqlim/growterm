## run @24,24
- 이벤트를 받아 종류별로 처리한다
- 투명 모드, 투명도, 제목 줄이 덮는 높이를 안다
- 투명 모드를 바꾸는 절차를 세 곳에서 실행한다
- 마우스 위치를 읽으려고 본문 시작 위치를 구한다
- 그릴 값을 모아 그리기를 시킨다

협력자: render_with_tabs, ime_cursor_rect_pixels, TabManager, MacWindow, GpuDrawer

## render_with_tabs @348,24
- 본문이 제목 줄 밑까지 올라가는지 판단한다
- 본문 시작 위치를 계산한다
- 받은 값으로 그릴 목록을 만들어 그린다

협력자: TabManager, GpuDrawer

## ime_cursor_rect_pixels @672,24
- 본문 시작 위치를 계산한다
- 커서 위치와 크기를 계산한다

## TabManager @348,248
- 탭 목록과 활성 탭을 안다
- 탭 바가 보이는지 안다
- 제목 줄과 탭 바 높이를 받아 본문 시작 위치를 계산한다
