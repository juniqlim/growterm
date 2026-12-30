## run @24,24
- 이벤트를 받아 종류별로 처리한다
- 창의 투명 모드를 바꾸고 새 제목 줄 높이를 Header에 알린다
- 그릴 값을 모아 그리기를 시킨다

협력자: Header, render_with_tabs, calc_cursor_rect, TabManager, MacWindow, GpuDrawer

## render_with_tabs @348,24
- 받은 값으로 그릴 목록을 만들어 그린다

협력자: Header, TabManager, GpuDrawer

## calc_cursor_rect @672,24
- 커서 위치와 크기를 계산한다

## Header @24,248
- 투명 모드인지, 얼마나 투명한지 안다
- 제목 줄이 본문을 덮는 높이를 안다
- 본문이 시작하는 위치를 안다
- 제목 줄과 탭 바가 끝나는 위치를 안다

협력자: TabManager

## TabManager @348,248
- 탭 목록과 활성 탭을 안다
- 탭 바가 보이는지 안다
- 제목 줄과 탭 바 높이를 받아 본문 시작 위치를 계산한다
