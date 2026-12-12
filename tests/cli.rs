use std::{fs, process::Command};

#[test]
fn resume_and_benchmark_without_changing_saved_rows() {
    let dir = std::env::temp_dir().join(format!("sequoia-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("results/sequence.txt");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sequoia"))
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap()
    };
    assert!(run(&["3"]).status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), "1 1\n2 2\n3 3\n");
    fs::write(&path, "1 1\n2 2\n3 3").unwrap();
    assert!(run(&["5"]).status.success());
    let saved = "1 1\n2 2\n3 3\n4 7\n5 8\n";
    assert!(run(&["4"]).status.success());
    let bench = run(&["bench", "4", "10"]);
    assert!(bench.status.success());
    assert!(String::from_utf8(bench.stdout).unwrap().contains("10 60 "));
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert!(!run(&["bench", "7", "10"]).status.success());
    fs::write(&path, "1 1\n2").unwrap();
    assert!(!run(&["5"]).status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), "1 1\n2");
    fs::remove_dir_all(dir).unwrap();
}
