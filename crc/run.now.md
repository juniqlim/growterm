## MousePress @24,24
- 누른 마우스를 프로그램이 받았는지 안다

## run @348,248
- 이벤트를 받아 종류별로 처리한다
- 단축키, 탭 전환과 닫기, 설정 다시 읽기를 실행한다
- 마우스로 무엇을 할지 판단하고 실행한다
- 제목 줄 높이와 투명도를 안다
- 스크롤바, 복사 깜빡임, 링크 밑줄을 언제 보일지 안다
- 그릴 값을 모아 그리기를 시킨다

협력자: MousePress, TabManager, Selection, CopyMode, SearchMode, Pomodoro, Keymap, GpuDrawer, render_with_tabs

## Selection @348,472
- 선택한 글자의 시작과 끝을 안다

## TabManager @24,472
- 탭 목록과 활성 탭을 안다
- 탭을 더하고 닫고 옮긴다
- 마우스 위치가 어느 탭인지 안다

## render_with_tabs @672,248
- 받은 값 18개로 그릴 목록을 만들어 그린다
- 복사 깜빡임이 끝났는지 판단한다

협력자: TabManager, Selection, GpuDrawer

## GpuDrawer @672,472
- 그릴 목록을 화면에 그린다
- 글자 한 칸의 크기를 안다
