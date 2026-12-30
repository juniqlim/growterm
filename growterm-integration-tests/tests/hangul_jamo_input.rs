use std::process::Command;
use std::time::Duration;

use growterm_integration_tests::{
    activate_by_pid, build_binary, bundle_for_ime, cleanup, korean_input_source_selected, parse_dump_rows,
    spawn_with_dump, wait_for_dump, wait_for_dump_matching,
};

/// 앱 실행 → osascript로 한글 자모(ㅎㅏㄴㄱㅡㄹ) 전송 → 엔터 →
/// 그리드에 조합된 "한글"이 나타나는지 검증.
#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn osascript_jamo_keystroke_produces_composed_hangul() {
    if std::env::var("GROWTERM_RUN_IME_COMPOSE_TEST").ok().as_deref() != Some("1") {
        eprintln!("skip: set GROWTERM_RUN_IME_COMPOSE_TEST=1 to run IME composition test");
        return;
    }

    if !korean_input_source_selected() {
        eprintln!("skip: Korean input source is not selected");
        return;
    }

    let bin = bundle_for_ime(&build_binary());
    let dump_path = std::env::temp_dir().join(format!(
        "growterm_jamo_{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&dump_path);

    let mut child = spawn_with_dump(&bin, &dump_path);

    let prompt = wait_for_dump(&dump_path, Duration::from_secs(10), None);
    assert!(prompt.is_some(), "셸 프롬프트가 렌더되지 않음");

    let pid = child.id();
    activate_by_pid(pid);

    let _ = std::fs::remove_file(&dump_path);

    let _ = Command::new("osascript")
        .arg("-e")
        .arg("tell application \"System Events\" to keystroke \"ㅎㅏㄴㄱㅡㄹ\"")
        .output();

    std::thread::sleep(Duration::from_secs(2));

    let _ = std::fs::remove_file(&dump_path);

    let _ = Command::new("osascript")
        .arg("-e")
        .arg("tell application \"System Events\" to keystroke return")
        .output();

    let dump_content = wait_for_dump(&dump_path, Duration::from_secs(10), None);

    cleanup(&mut child, &dump_path);

    let content = dump_content.expect("한글 입력 후 그리드 덤프가 생성되지 않음");
    let rows = parse_dump_rows(&content);
    let all_text: String = rows.join("\n");
    let compact: String = all_text.chars().filter(|c| *c != ' ' && *c != '\0').collect();

    assert!(
        compact.contains("한글"),
        "자모가 조합되지 않음. '한글'이 기대되지만 실제 그리드:\n{all_text}"
    );
}

/// 새 창을 만들자마자 키 창으로 삼으면 IME가 붙지 않아 자모가 풀려 들어온다.
#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn hangul_composes_in_a_window_split_from_tabs() {
    composes_after("split", &["key code 17 using command down", "key code 2 using {command down, shift down}"]);
}

#[test]
#[ignore = "launches the app; run with `cargo test -- --ignored`"]
fn hangul_composes_in_a_new_window() {
    composes_after("new_window", &["key code 45 using command down"]);
}

/// `steps`로 새 창을 띄운 뒤, 클릭하지 않고 바로 두벌식으로 "한글"을 친다.
fn composes_after(name: &str, steps: &[&str]) {
    if std::env::var("GROWTERM_RUN_IME_COMPOSE_TEST").ok().as_deref() != Some("1") {
        eprintln!("skip: set GROWTERM_RUN_IME_COMPOSE_TEST=1 to run IME composition test");
        return;
    }
    if !korean_input_source_selected() {
        eprintln!("skip: Korean input source is not selected");
        return;
    }

    let bin = bundle_for_ime(&build_binary());
    let dump_path = std::env::temp_dir().join(format!("growterm_{name}_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&dump_path);
    let mut child = spawn_with_dump(&bin, &dump_path);
    let prompt = wait_for_dump(&dump_path, Duration::from_secs(10), None);
    activate_by_pid(child.id());

    let mut typed = Ok(());
    for step in steps {
        typed = typed.and_then(|()| press(step));
        std::thread::sleep(Duration::from_millis(1500));
    }
    // 입력기가 이 앱을 처음 보는 컴퓨터에서는 첫 음절을 놓치므로 두 번 친다.
    for code in [5, 40, 1, 15, 46, 3, 5, 40, 1, 15, 46, 3, 49] {
        typed = typed.and_then(|()| press(&format!("key code {code}")));
    }

    let composed = |content: &str| {
        let text: String = parse_dump_rows(content).concat();
        text.replace([' ', '\0'], "").contains("한글")
    };
    let last = wait_for_dump_matching(&dump_path, Duration::from_secs(5), &mut child, composed);
    cleanup(&mut child, &dump_path);

    assert!(prompt.is_some(), "셸 프롬프트가 렌더되지 않음");
    typed.expect("키를 보내지 못함 (손쉬운 사용 권한 필요)");
    let last = last.expect("그리드 덤프가 생성되지 않음");
    assert!(composed(&last), "새 창에서 한글이 조합되지 않음:\n{last}");
}

fn press(key: &str) -> Result<(), String> {
    let script = format!("tell application \"System Events\" to {key}");
    let output = Command::new("osascript").arg("-e").arg(&script).output().expect("osascript");
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}
