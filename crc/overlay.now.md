## run @24,24
- 이벤트를 받아 종류별로 처리한다
- 스크롤바를 언제까지 보일지 안다
- 복사한 줄과 깜빡이기 시작한 때를 안다
- 깜빡임이 끝나면 지운다
- 밑줄 그을 링크 위치를 알고, 바뀌었는지 비교한다
- 그릴 값을 모아 그리기를 시킨다

협력자: render_with_tabs, TabManager, Selection, Pomodoro, SearchMode

## render_with_tabs @348,24
- 받은 값으로 그릴 목록을 만들어 그린다
- 복사 깜빡임이 끝났는지 판단한다

협력자: TabManager, Selection, GpuDrawer
