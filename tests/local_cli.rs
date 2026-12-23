//! The standalone executor handles local computation and declines provider requests.
use std::{fs, process::Command};

#[test]
fn local_programs_and_unavailable_routes_are_distinct() {
    let path = std::env::temp_dir().join(format!("mosaic-local-{}.mosaic", std::process::id()));
    let run = |source| {
        fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_mosaic"))
            .arg("run")
            .arg(&path)
            .output()
            .unwrap()
    };
    let ok = run("|(+ 19 23)|");
    assert!(ok.status.success());
    assert_eq!(ok.stdout, b"42\n");
    for program in [r#""hello""#, r#"(/ train:demo:status "hello")"#] {
        let declined = run(program);
        assert!(!declined.status.success());
        assert!(String::from_utf8_lossy(&declined.stderr).contains("local forms only"));
    }
    fs::remove_file(path).unwrap();
}
