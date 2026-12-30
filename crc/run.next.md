## Pointer @24,24
- press: 누르면 할 일을 정한다
- drag: 끌면 할 일을 정한다
- release: 떼면 할 일을 정한다
- hover: 움직이면 위치를 기억한다
- hovered_tab: 마우스가 올라간 탭을 안다

협력자: Header, TabManager

## TerminalWindow @348,248
- run: 이벤트를 꺼내 담당 카드에 전달한다
- on_key, on_mouse: 키와 마우스에 맞는 동작을 실행한다
- on_resize: 창 크기에 맞춘다
- change_tab, close_tab: 탭을 바꾸고 닫는다
- reload_config: 설정을 다시 읽는다
- frame_view, render: 그릴 값을 모아 그리게 한다

협력자: Pointer, Overlay, Header, FrameView, paint, TabManager, Selection, CopyMode, SearchMode, Pomodoro, Keymap, GpuDrawer

## Overlay @348,24
- show_scrollbar: 스크롤바를 잠깐 보인다
- flash_rows: 복사한 줄을 깜빡인다
- underline: 링크에 밑줄을 긋는다
- scrollbar_visible, flashing_rows, underlined: 지금 보일 것을 안다

## Header @24,248
- set_transparent: 투명 모드를 바꾼다
- set_title_height: 제목 줄 높이를 기억한다
- content_top: 본문이 시작하는 위치를 계산한다
- opacity: 투명도를 안다

협력자: TabManager

## FrameView @672,24
- 화면 한 장에 필요한 값을 안다: 메서드 없이 필드만

## Selection @348,472
- normalized: 선택한 글자의 시작과 끝을 안다

## TabManager @24,472
- tabs, active_tab: 탭 목록과 활성 탭을 안다
- add_tab, close_tab, move_tab: 탭을 더하고 닫고 옮긴다
- tab_index_at_x: 마우스 위치가 어느 탭인지 안다

## paint @672,248
- paint: FrameView로 그릴 목록을 만들어 그린다

협력자: FrameView, GpuDrawer

## GpuDrawer @672,472
- draw: 그릴 목록을 화면에 그린다
- cell_size: 글자 한 칸의 크기를 안다
