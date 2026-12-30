## run @24,24
- 화면에 필요한 값을 모아 FrameView에 담는다
- FrameView 하나를 넘겨 그리기를 시킨다

협력자: FrameView, paint, Overlay, Pointer, SearchMode, Pomodoro

## FrameView @24,248
- 화면 한 장에 필요한 값을 안다
- 활성 탭에서 보이는 글자와 커서를 읽어 담는다
- 스크롤바 손잡이의 위치와 크기를 계산해 담는다
- 탭 바에 보일 내용을 담는다

협력자: TabManager, Selection, Header

## paint @348,24
- FrameView로 그릴 목록을 만들고 꾸며서 그리기를 시킨다

협력자: FrameView, generate_with_offset, decorate, GpuDrawer

## generate_with_offset @348,248
- 글자, 커서, 선택 영역, 조합 중인 글자로 그릴 목록을 만든다

## decorate @672,248
- 링크 밑줄과 복사 깜빡임을 글자에 입힌다
- 찾은 글자를 색칠한다
- 맨 아랫줄에 검색 줄을 써넣는다

협력자: FrameView

## GpuDrawer @672,24
- 그릴 목록과 탭 바, 스크롤바를 화면에 그린다
