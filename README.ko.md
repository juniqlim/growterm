<p align="center">
  <img src="assets/banner.svg" alt="growTerm banner" width="100%"/>
</p>

[English](README.md)

자라나는 터미널 앱 — Rust로 만든 GPU 가속 터미널 에뮬레이터. macOS 지원. 몇 가지 재밌는 기능 포함.

## 설계 목표

- **Modular**: 각 모듈은 하나의 책임만 갖는다. 클립보드 복사를 고칠 때 VT 파서를 몰라도 된다.
- **Testable**: 순수 함수와 상태 머신은 단위 테스트로, 모듈 간 연동은 통합 테스트로 검증한다.
- **Evolvable**: 가역적 구조라서 안심하고 변화하고, 성장하고, 진화할 수 있다.

## 특징

- **GPU 렌더링** — wgpu 기반 2-pass 렌더링 (배경 + 글리프)
- **탭** — Cmd+T/W로 열기/닫기, Cmd+1-9로 전환, Cmd+Shift+[/]로 순환, 탭바 클릭, 탭에 마우스를 올려 ×로 닫기, 새 탭은 현재 작업 디렉토리 상속
- **VT 파싱** — SGR 속성 (볼드, 딤, 이탤릭, 밑줄, 취소선, 반전), 256/RGB 컬러, 커서 이동, 화면 지우기
- **TUI 앱 지원** — 대체 화면, 스크롤 영역, 마우스 트래킹 (SGR), 브래킷 붙여넣기, 동기 출력, 커서 가시성 (DECTCEM)
- **스크롤백** — 10,000줄 히스토리, Cmd+PageUp/PageDown, 드래그 가능한 자동 숨김 스크롤바
- **세션 복원** — 앱을 다시 켜면 열려 있던 창과 탭이 폴더, 지난 화면 기록과 함께 돌아온다(실행 중이던 프로그램은 이어지지 않는다). 기록은 본인만 읽을 수 있는 `~/.config/growterm/session.toml`에 저장되며, `restore_history = false`로 끈다
- **복사 모드** — Vim 스타일 복사 모드 (Cmd+Shift+C), hjkl 내비게이션
- **마우스 선택 & 클립보드** — 와이드 문자 인식 드래그 선택, Cmd+C/V, Cmd+A로 입력 줄 복사
- **URL 하이라이트** — Cmd+호버로 URL 밑줄 표시 및 감지
- **뽀모도로 타이머** — 설정 가능한 작업/휴식 사이클, 입력 차단 (기본 25분/3분), 메뉴에서 리셋
- **응답 타이머** — 탭별 명령 응답 시간 측정
- **코칭** — AI 코칭 레이어, 자동 줄바꿈 (Claude CLI 사용)
- **폰트 줌** — Cmd+=/- 로 크기 조절 (8pt–72pt)
- **박스 드로잉** — 가는 선, 굵은 선, 이중 선, 둥근 모서리 문자의 기하학적 렌더링
- **키보드** — xterm 스타일 인코딩, Shift/Ctrl/Alt 조합키, kitty 키보드 프로토콜

## 단축키

| 단축키 | 동작 |
|---|---|
| Cmd+N | 새 창 |
| Cmd+T | 새 탭 |
| Cmd+W | 탭 닫기 |
| Cmd+1–9 | 탭 번호로 전환 |
| Cmd+Option+1–9 | 창 번호로 전환 (창이 여럿이면 제목에 번호 표시) |
| Cmd+Shift+[ / ] | 이전 / 다음 탭 |
| Cmd+Shift+D | 탭을 창으로 나눠 배치: 2개는 좌우, 3~4개는 4등분 (5번째부터는 1번 탭 창에 남음) |
| Cmd+Shift+M | 모든 창의 탭을 이 창으로 모으고, 나누기 전 크기로 되돌림 |
| Cmd+C | 복사 |
| Cmd+V | 붙여넣기 |
| Cmd+A | 입력 줄 클립보드 복사 |
| Cmd+= / Cmd+- | 줌 인 / 아웃 |
| Cmd+PageUp/Down | 한 페이지 스크롤 |
| Cmd+Home / End | 최상단 / 최하단 스크롤 |
| Cmd+Click | 커서 아래 URL 열기 |
| Shift+드래그 | 마우스를 쓰는 프로그램 안에서 글자 선택 |
| `` ` `` 또는 Cmd+Shift+C | 복사 모드 진입 / 종료 |
| Cmd+P | 뽀모도로 타이머 토글 |
| Cmd+R | 응답 타이머 토글 |
| Cmd+Shift+R | 설정 리로드 |

AI 코칭, 반투명 모드, 뽀모도로 리셋은 전용 키가 없다. View 메뉴에서 실행하거나 키를
지정한다. 단축키는 모두 바꿀 수 있다: [단축키 설정](#단축키-설정-macos).

### 리눅스에서

GNOME과 X11이 Super 키를 가져가므로, 단축키는 Ctrl과 Alt 위에 놓인다.
메뉴바도 없어서, 토글들과 뽀모도로 리셋은 독 아이콘 우클릭 메뉴에 있다.

| 단축키 | 동작 |
|---|---|
| Ctrl+C | 선택 영역 복사 |
| Ctrl+V | 붙여넣기 |
| Ctrl+A | 입력 줄 클립보드 복사 |
| Shift+드래그 | 마우스를 쓰는 프로그램 안에서 글자 선택 |
| Ctrl+Shift+N | 새 창 |
| Ctrl+Shift+T | 새 탭 |
| Ctrl+Shift+W | 탭 닫기 |
| Ctrl+Shift+M | 모든 창의 탭을 이 창으로 모으기 |
| Ctrl+Shift+F | 검색 |
| Alt+1–9 | 탭 번호로 전환 |
| Alt+[ / Alt+] | 이전 / 다음 탭 |
| Ctrl+= / Ctrl+- | 줌 인 / 아웃 |
| Ctrl+Shift+PageUp/Down | 한 페이지 스크롤 |
| Ctrl+Shift+Home / End | 최상단 / 최하단 스크롤 |
| Ctrl+Shift+P | 뽀모도로 타이머 토글 |
| Ctrl+Shift+R | 응답 타이머 토글 |
| Ctrl+Shift+K | AI 코칭 토글 |
| Ctrl+Shift+O | 반투명 모드 토글 |
| Ctrl+Shift+L | 설정 리로드 |

**Ctrl+C는 선택 영역이 있을 때만 복사한다.** 선택이 없으면 SIGINT 그대로라,
폭주하는 프로그램은 여전히 멈출 수 있다. Ctrl+V와 Ctrl+A는 그런 구분이
불가능해서 셸의 literal-next와 줄 맨 앞 이동을 가린다. 그 둘을 남겨두고 싶으면
Ctrl+Shift+C/V/A가 같은 일을 한다.

복사 모드는 `` ` ``로 진입한다. Ctrl+Shift+C가 복사이므로 Cmd+Shift+C에
대응하는 리눅스 키는 없다.

### 복사 모드

| 키 | 동작 |
|---|---|
| j / k | 1줄 아래 / 위 이동 |
| h / l | 10줄 위 / 아래 이동 |
| v | 비주얼 모드 토글 (여러 줄 범위 선택) |
| Cmd+C | 선택 영역 복사 후 복사 모드 종료 |

## 설정

설정 파일은 `~/.config/growterm/config.toml`에 저장된다. 모든 항목은 선택적이며, 생략하면 기본값이 사용된다.

```toml
font_family = "FiraCodeNerdFontMono-Retina"  # 폰트 이름
font_size = 32.0                              # 폰트 크기 (pt)
pomodoro = false                              # 뽀모도로 타이머 활성화
pomodoro_work_seconds = 1500                  # 작업 시간 (초)
pomodoro_break_seconds = 180                  # 휴식 시간 (초)
response_timer = false                        # 응답 타이머 활성화
restore_history = true                        # 다시 켤 때 지난 화면 기록 복원
coaching = true                               # AI 코칭 활성화
coaching_command = "claude -p ..."            # 커스텀 코칭 명령어
transparent_tab_bar = false                   # 탭/타이틀바 투명화
header_opacity = 0.8                          # 탭바 불투명도 (0.0–1.0)
unfocused_tint = 0.25                         # 포커스 잃은 창을 회색으로 (0.0 = 끄기)
window_width = 800                            # 초기 윈도우 너비
window_height = 600                           # 초기 윈도우 높이
window_x = 100                                # 윈도우 x 위치
window_y = 50                                 # 윈도우 y 위치

[copy_mode_keys]
down = "j"                                    # 단일 키 또는 배열
up = "k"
visual = "v"
half_page_down = ["h", "d"]
half_page_up = ["l", "u"]
yank = "y"
open_url = "o"
exit = ["q", "Escape", "`"]
```

기존 개별 설정 파일(`pomodoro_enabled` 등)은 첫 로드 시 `config.toml`로 자동 마이그레이션된다.

### 단축키 설정 (macOS)

바꾸고 싶은 것만 적으면 된다. 아래는 기본값이다. 저장한 뒤 Cmd+Shift+R을 누르면
모든 창과 탭 표시, View 메뉴에 함께 반영된다.

```toml
[shortcuts]
new_window = "cmd+n"
detach_tab = "cmd+shift+n"
split_tabs = "cmd+shift+d"
gather_tabs = "cmd+shift+m"
new_tab = "cmd+t"
close_tab = "cmd+w"
next_window = "cmd+`"
prev_window = "cmd+shift+`"
next_tab = "cmd+shift+]"
prev_tab = "cmd+shift+["
select_tab = "cmd"                            # 1–9와 함께 누름
select_window = "cmd+option"                  # 1–9와 함께 누름
page_up = "cmd+pageup"
page_down = "cmd+pagedown"
scroll_to_top = "cmd+home"
scroll_to_bottom = "cmd+end"
copy_input_line = "cmd+a"
copy_mode = "cmd+shift+c"
copy = "cmd+c"
paste = "cmd+v"
search = "cmd+f"
zoom_in = "cmd+="
zoom_out = "cmd+-"
pomodoro = "cmd+p"
reset_pomodoro = ""                           # 단축키 없음
response_timer = "cmd+r"
coaching = ""
transparent_mode = ""
reload_config = "cmd+shift+r"
```

- 보조키는 `cmd`, `shift`, `ctrl`, `option`이다. `cmd`는 반드시 들어가야 한다. `cmd` 없는 키는 셸의 몫이다.
- 키는 글자, 숫자, 기호와 `escape`, `return`, `tab`, `space`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1`–`f12`를 쓴다. 1–9는 `select_tab`과 `select_window` 전용이다.
- `""`로 적으면 그 단축키를 끈다.
- 쓸 수 없는 항목은 기본값으로 남고, 창 제목에 이유가 표시된다.
- Cmd+Shift+3/4/5(스크린샷)처럼 macOS가 먼저 가져가는 키는 growTerm에 오지 않는다. Cmd+Q는 항상 종료다.

리눅스 단축키는 고정이다.

### 코칭

뽀모도로 휴식이 시작되면, growTerm이 작업 세션 동안의 터미널 출력을 캡처해서 AI에게 코칭 피드백을 요청한다. 응답은 휴식 중 오버레이로 표시된다.

**기본 동작** — Claude CLI(`claude -p`)를 사용하며, 기본 시스템 프롬프트:

> 당신은 코치입니다. 판단하거나 가르치지 마세요. 관찰한 내용을 짧게 알려주고, 사용자가 미처 보지 못했을 부분을 질문으로 던져주세요. 한국어로 3-4문장 이내로 답하세요.

**다른 모델 사용** — `coaching_command`에 원하는 셸 명령을 설정한다. 터미널 출력이 stdin으로 전달된다.

```toml
# 예: GPT-4o 사용
coaching_command = "openai api chat.completions.create -m gpt-4o"

# 예: 로컬 Ollama 모델 사용
coaching_command = "ollama run llama3"

# 예: Claude에 커스텀 프롬프트 사용
coaching_command = "claude --system-prompt 'You are a concise code reviewer.' -p"
```

## 아키텍처

```
키 입력 → 입력 인코딩 → PTY
                         ↓
                      VT 파서
                         ↓
                        그리드
                         ↓
                    렌더 커맨드
                         ↓
                     GPU 렌더링 → 화면
```

### 공유 타입
모든 모듈이 함께 쓰는 데이터 타입 (`Cell`, `Color`, `KeyEvent` 등). 모듈끼리 대화하기 위한 공통 언어.

### 입력 인코딩
키 입력을 셸이 알아듣는 바이트로 번역한다.

`Ctrl+C → \x03` · `↑ → \x1b[A`

### PTY
PTY(Pseudo-Terminal, 가상 터미널)는 우리 앱과 셸 사이의 파이프. 셸을 속여서 진짜 터미널에 연결된 것처럼 만든다.

`\x03 → shell → \x1b[31mHello`

### VT 파서
셸이 보낸 바이트를 구조화된 명령으로 해석한다.

`\x1b[31mHi → [SetColor(Red), Print('H'), Print('i')]`

### 그리드
스프레드시트 같은 2D 셀 격자. 각 문자를 위치와 스타일과 함께 저장한다. 스크롤백 히스토리도 보관.

`[SetColor(Red), Print('H')] → grid[row=0][col=0] = 'H' (red)`

### 렌더 커맨드
그리드를 읽어서 그리기 목록을 만든다. 커서, 선택 영역, IME 오버레이도 덧붙인다.

`grid[0][0]='H'(red) → DrawCell { row:0, col:0, char:'H', fg:#FF0000, bg:#000000 }`

### GPU 렌더링
그리기 목록을 받아서 GPU로 실제 픽셀을 화면에 찍는다. 각 문자를 비트맵으로 만들어 윈도우 위에 합성.

`DrawCell { char:'H', fg:#FF0000 } → 화면의 픽셀`

### macOS
윈도우를 만들고, OS에서 마우스/키보드 이벤트를 받고, IME(한글 입력)를 처리해서 앱으로 넘긴다.

### 앱
지휘자. 모든 모듈을 연결한다: 키 입력이 들어오고, 셸 출력이 돌아오고, 그리드가 갱신되고, 화면이 다시 그려진다.

## 빌드 & 실행

```bash
cargo build --release
cargo run -p growterm-app
```

### macOS 앱으로 설치

```bash
./install.sh
```

릴리스 바이너리를 빌드하고 `growTerm.app`을 `/Applications`에 설치한다.

## 테스트

```bash
cargo test
```

717개 이상 테스트 (단위 + 통합).

## 요구사항

- Rust (stable)
- macOS (wgpu Metal 백엔드)

## 라이선스

MIT
