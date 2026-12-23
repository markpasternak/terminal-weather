use std::process::Command;

/// An agent or a script that runs the check looks at its own shell, and would
/// get a wrong answer about the terminal of the user.
#[test]
fn check_refuses_to_judge_without_a_terminal() {
    let output = Command::new(env!("CARGO_BIN_EXE_terminal-weather"))
        .arg("--check")
        .output()
        .expect("the app starts");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.contains("Run it yourself, in the terminal"),
        "{message}"
    );
}
