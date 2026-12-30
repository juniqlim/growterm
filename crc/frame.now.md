## run @24,24
- 화면에 필요한 값을 여러 곳에서 모은다
- 값 16개를 하나씩 넘겨 그리기를 시킨다

협력자: render_with_tabs, TabManager, Selection, Overlay, Header, Pointer, SearchMode, Pomodoro

## render_with_tabs @348,24
- 활성 탭에서 보이는 글자와 커서를 읽는다
- 스크롤바 손잡이의 위치와 크기를 계산한다
- 링크 밑줄과 복사 깜빡임을 글자에 입힌다
- 찾은 글자를 색칠하고 검색 줄을 써넣는다
- 탭 바에 보일 내용을 모아 그리기를 시킨다

협력자: TabManager, Selection, Header, generate_with_offset, GpuDrawer

## generate_with_offset @348,248
- 글자, 커서, 선택 영역, 조합 중인 글자로 그릴 목록을 만든다

## GpuDrawer @672,24
- 그릴 목록과 탭 바, 스크롤바를 화면에 그린다
