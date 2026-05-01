use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

#[test]
fn sample_command_emits_json_case() {
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    cmd.arg("sample")
        .assert()
        .success()
        .stdout(predicate::str::contains("Overloaded evenings"))
        .stdout(predicate::str::contains("parameters"));
}

#[test]
fn analyze_sample_prints_dashboard() {
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    cmd.args(["analyze", "--sample", "--limit", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Raw paths"))
        .stdout(predicate::str::contains("Sensitivity drivers"));
}

#[test]
fn analyze_sample_json_is_valid() {
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    let out = cmd
        .args(["analyze", "--sample", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["raw_combination_count"], 36);
    assert!(value["viable_count"].as_u64().unwrap() > 0);
}

#[test]
fn receipt_sample_mentions_option_space() {
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    cmd.args(["receipt", "--sample", "--path", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Option-space receipt"));
}

#[test]
fn default_command_has_non_tty_fallback() {
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Morphica decision field"));
}

#[test]
fn analyzes_custom_json_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("case.json");
    let sample = Command::cargo_bin("morphica")
        .unwrap()
        .arg("sample")
        .output()
        .unwrap();
    fs::write(&file, sample.stdout).unwrap();
    let mut cmd = Command::cargo_bin("morphica").unwrap();
    cmd.args(["analyze", "--input", file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Overloaded evenings"));
}
