## run @24,24
- FrameView를 만들어 각자 보일 것을 담게 한다
- FrameView 하나를 넘겨 그리기를 시킨다

협력자: FrameView, paint, Overlay, Pointer, SearchMode, Pomodoro

## FrameView @24,248
- 화면 한 장에 필요한 값을 안다
- 활성 탭에서 보이는 글자와 커서로 그릴 목록을 만들어 담는다
- 스크롤바 손잡이의 위치와 크기를 계산해 담는다
- 탭 바에 보일 내용을 담는다

협력자: TabManager, Selection, Header, generate_with_offset

## paint @348,24
- FrameView의 그릴 목록을 꾸며서 그리기를 시킨다

협력자: FrameView, decorate, GpuDrawer

## generate_with_offset @348,248
- 글자, 커서, 선택 영역, 조합 중인 글자로 그릴 목록을 만든다

## decorate @672,248
- 링크 밑줄과 복사 깜빡임을 글자에 입힌다
- 찾은 글자를 색칠한다
- 맨 아랫줄에 검색 줄을 써넣는다

협력자: FrameView

## GpuDrawer @672,24
- 그릴 목록과 탭 바, 스크롤바를 화면에 그린다

## Overlay @24,472
- 지금 보일 스크롤바, 깜빡임, 링크 밑줄을 FrameView에 담는다

협력자: FrameView

## Pointer @348,472
- 끌거나 가리키는 탭을 FrameView에 담는다
- 스크롤바를 잡고 있으면 계속 보이게 한다

협력자: FrameView

## SearchMode @672,472
- 찾은 글자와 검색 줄을 FrameView에 담는다

협력자: FrameView

## Pomodoro @996,472
- 쉬는 동안 화면을 덮을 문구를 FrameView에 담는다

협력자: FrameView
