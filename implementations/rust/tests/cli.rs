use std::{
    env, fs,
    io::Write,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn repl_uses_one_session_for_multiline_input_and_recovers_after_syntax_errors() {
    let mut process = Command::new(env!("CARGO_BIN_EXE_enzo"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#")
$x: 4;
f: (
    param $n: ;
    return($x + $n);
);
f(2);
[9, 7] then $this.2;
"#,
        )
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "error: unmatched parenthesis\n\t)\n6\n7\n"
    );
}

#[test]
fn file_includes_are_relative_skip_repeats_and_share_a_session() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("enzo-cli-{}-{nonce}", std::process::id()));
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("program.enzo"), "@include nested/library.enzo\n@include nested/library.enzo\n@include absent.enzo\n$number;\n").unwrap();
    fs::write(
        root.join("nested/library.enzo"),
        "@include ../program.enzo\n/'\n@include commented-out.enzo\n'/\n$number: 42;\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_enzo"))
        .arg(root.join("program.enzo"))
        .output();
    fs::remove_dir_all(root).unwrap();
    let output = output.unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "error: included file not found: absent.enzo\n\t@include absent.enzo\n42\n"
    );
}
