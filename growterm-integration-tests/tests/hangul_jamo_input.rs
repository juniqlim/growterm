//! 두벌식으로 친 한글이 창에서 조합되는지 실제 입력기로 검증한다.
//!
//! 입력기는 맨 앞 창에만 붙으므로 도는 동안 포커스를 가져간다. 그 시간을 줄이려고
//! 키를 한 스크립트로 몰아 보내고, 끝나면 쓰던 앱으로 포커스를 돌려준다.

use std::path::Path;
use std::process::{Child, Command};
use std::time::Duration;

use growterm_integration_tests::{
    build_binary, bundle_for_ime, cleanup, korean_input_source_selected, parse_dump_rows,
    spawn_with_dump, wait_for_dump, wait_for_dump_matching,
};

/// 창을 띄우는 방법과, 그 창을 클릭하지 않고 바로 칠 단어.
/// 다른 창의 글자를 보고 통과하지 않도록 단어가 모두 다르다.
struct Step {
    name: &'static str,
    open: &'static [&'static str],
    windows: usize,
    keys: &'static [u16],
    word: &'static str,
}

const STEPS: &[Step] = &[
    // 입력기가 이 앱을 처음 보는 컴퓨터에서는 첫 음절을 놓치므로 두 번 친다.
    Step { name: "첫 창", open: &[], windows: 1, keys: &[5, 40, 1, 15, 46, 3, 5, 40, 1, 15, 46, 3], word: "한글" },
    // 새 창을 만들자마자 키 창으로 삼으면 IME가 붙지 않아 여기서 자모가 풀린다.
    Step {
        name: "탭을 나눈 창",
        open: &["key code 17 using command down", "key code 2 using {command down, shift down}"],
        windows: 2,
        keys: &[1, 40, 12, 37],
        word: "나비",
    },
    Step { name: "새 창", open: &["key code 45 using command down"], windows: 3, keys: &[14, 45, 12, 45], word: "두부" },
];

/// 앱을 띄우는 시간이 길어 한 번만 띄우고 창을 차례로 확인한다.
#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn hangul_composes_in_every_window() {
    if std::env::var("GROWTERM_RUN_IME_COMPOSE_TEST").ok().as_deref() != Some("1") {
        eprintln!("skip: set GROWTERM_RUN_IME_COMPOSE_TEST=1 to run IME composition test");
        return;
    }
    if !korean_input_source_selected() {
        eprintln!("skip: Korean input source is not selected");
        return;
    }

    let bin = bundle_for_ime(&build_binary());
    let dump_path = std::env::temp_dir().join(format!("growterm_ime_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&dump_path);

    let previous = system_events("unix id of first process whose frontmost is true");
    let mut child = spawn_with_dump(&bin, &dump_path);
    let result = wait_for_dump(&dump_path, Duration::from_secs(10), None)
        .ok_or("셸 프롬프트가 렌더되지 않음".to_string())
        .and_then(|_| STEPS.iter().try_for_each(|step| composes(&mut child, &dump_path, step)));
    cleanup(&mut child, &dump_path);
    if let Ok(pid) = previous {
        let _ = system_events(&format!("set frontmost of (first process whose unix id is {pid}) to true"));
    }
    result.unwrap();
}

fn composes(child: &mut Child, dump_path: &Path, step: &Step) -> Result<(), String> {
    system_events(&typing_script(child.id(), step)).map_err(|e| {
        format!("{}: 키를 보내지 못함 (손쉬운 사용 권한이 필요하고, 도는 동안 다른 앱을 누르면 안 됨): {e}", step.name)
    })?;
    let composed = |content: &str| {
        let text: String = parse_dump_rows(content).concat();
        text.replace([' ', '\0'], "").contains(step.word)
    };
    match wait_for_dump_matching(dump_path, Duration::from_secs(3), child, composed) {
        Some(last) if composed(&last) => Ok(()),
        last => Err(format!("{}: '{}'가 조합되지 않음:\n{}", step.name, step.word, last.unwrap_or_default())),
    }
}

/// 키는 그때 맨 앞에 있는 앱으로 간다. 쓰던 터미널에 치지 않도록 누를 때마다 확인한다.
///
/// 앱을 변수에 담아 두면 AppleScript가 PID가 아닌 이름으로 다시 찾아, 켜져 있는 다른
/// growTerm을 가리킨다. 그래서 매번 PID로 찾는다.
fn typing_script(pid: u32, step: &Step) -> String {
    let windows = step.windows;
    let app = format!("(first process whose unix id is {pid})");
    let front = "(unix id of first process whose frontmost is true)";
    let guard = format!("if {front} is not {pid} then error \"lost focus to \" & (name of first process whose frontmost is true)");
    let open: String = step.open.iter().map(|key| format!("{guard}\n{key}\n")).collect();
    let space = 49;
    let word: String = step.keys.iter().chain([&space]).map(|key| format!("{guard}\nkey code {key}\n")).collect();
    format!(
        "repeat 50 times
            if {front} is {pid} then exit repeat
            set frontmost of {app} to true
            delay 0.05
        end repeat
        delay 0.3
        {open}
        repeat 60 times
            if (count windows of {app}) is {windows} then exit repeat
            delay 0.05
        end repeat
        if (count windows of {app}) is not {windows} then error \"expected {windows} windows\"
        delay 0.3
        {word}"
    )
}

fn system_events(body: &str) -> Result<String, String> {
    let script = format!("tell application \"System Events\"\n{body}\nend tell");
    let output = Command::new("osascript").arg("-e").arg(&script).output().expect("osascript");
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}
