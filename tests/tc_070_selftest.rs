// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! TC-070: the self-test run and the list in the build, with shell scripts as
//! the program and its runner.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "in a test, a panic is the failure report"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_cli_kit::Outcome;
use ix_cli_kit::evidence_kit::{RunRecord, ShippedTest, Status, Tool};
use ix_cli_kit::selftest::source::{Layout, embed, listed_tests};
use ix_cli_kit::selftest::{Request, SelfTest, outcome};
use ix_trace_rs::trace;

const CASES: &[ShippedTest] = &[
    ShippedTest {
        target: "adds",
        id: "two_and_two",
        criteria: &["FR-001-AC-1"],
    },
    ShippedTest {
        target: "adds",
        id: "a_wrong_sum_is_noticed",
        criteria: &["FR-001-AC-1"],
    },
];
const FUNCTIONS: &str = r#"[{
    "name": "Adding", "use": "Add numbers.", "wrongResult": "A wrong sum.",
    "noticed": "Add them by hand.",
    "tests": [
        {"name": "two_and_two", "checks": "2 + 2",
         "criteria": [{"id": "FR-001-AC-1", "checked": "One sum.", "notChecked": "Others."}]},
        {"name": "a_wrong_sum_is_noticed", "checks": "2 + 2", "fault": "The sum is 5.",
         "criteria": [{"id": "FR-001-AC-1", "checked": "One sum.", "notChecked": "Others."}]}
    ]
}]"#;

fn sum() -> SelfTest<'static> {
    SelfTest {
        tool: Tool {
            name: "Sum",
            program: "sum",
            program_variable: "SUM_SELFTEST_BINARY",
            guide_url: "https://example.org/guide",
            defect_note: "These are the known defects.",
            limits: &[],
        },
        version: "1.2.3",
        target: "here",
        runner_url: "https://example.org/sum-runner.tar.gz",
        cases: CASES,
        functions: FUNCTIONS,
        statements: &[("FR-001-AC-1", "The sum of two numbers is right.")],
        validation: &[(
            "spec/validation/IU-001-intended-use.md",
            "# Use\n\nAdding.\n",
        )],
        anomalies: &[("spec/anomalies/AN-001.md", "Slow with large numbers.\n")],
    }
}

/// A directory with the program, its runners below the cache and room for output.
struct Machine(PathBuf);

impl Machine {
    /// The runner answers for each test with the lines of `answers`.
    fn new(name: &str, answers: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tc_070_{name}"));
        let _ = fs::remove_dir_all(&root);
        let machine = Self(root);
        machine.script("sum", "echo 'sum 1.2.3 (abc)'");
        machine.script(
            "cache/sum/selftest/v1.2.3/here/adds",
            &format!(
                "case \"$1\" in --list) printf 'two_and_two: test\\na_wrong_sum_is_noticed: \
                 test\\n'; exit;; esac\ntest -x \"$SUM_SELFTEST_BINARY\" || exit 9\n\
                 case \"$2\" in\n{answers}\nesac"
            ),
        );
        machine
    }

    /// Written by a child, so that no test holds a program open while another
    /// one starts it.
    fn script(&self, path: &str, body: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        let status = Command::new("/bin/sh")
            .args([
                "-c",
                "printf '#!/bin/sh\\n%s\\n' \"$2\" > \"$1\" && chmod 755 \"$1\"",
                "sh",
            ])
            .arg(&path)
            .arg(body)
            .status();
        assert!(status.expect("a shell").success());
    }

    fn ask(&self, cases: &[&str], kit: Option<&str>) -> Result<RunRecord, (Outcome, String)> {
        let request = Request {
            directory: self.0.clone(),
            cache: "cache".into(),
            cases: cases.iter().map(|id| (*id).to_owned()).collect(),
            out: "out/run.json".into(),
            kit: kit.map(PathBuf::from),
        };
        (sum().run(&self.0.join("sum"), &request))
            .map_err(|error| (error.outcome(), error.to_string()))
    }

    fn refusal(&self, cases: &[&str], kit: Option<&str>) -> String {
        let (outcome, message) = self.ask(cases, kit).expect_err("a refusal");
        assert_eq!(outcome, Outcome::Invalid, "{message}");
        assert!(!self.0.join("out/run.json").exists(), "nothing is written");
        message
    }
}

const GOOD: &str = "*) echo 'test result: ok. 1 passed; 0 failed';;";

#[trace("FR-023-AC-1")]
#[test]
fn tc_070_the_list_gives_the_tests_in_order() {
    assert_eq!(sum().list(), "two_and_two\na_wrong_sum_is_noticed\n");
}

#[trace("FR-023-AC-2", "FR-023-AC-4", "FR-023-AC-5")]
#[test]
fn tc_070_a_good_run_gives_a_record_and_a_kit() {
    let machine = Machine::new("good", GOOD);
    let record = machine.ask(&[], Some("kit.md")).expect("a run");
    assert_eq!(outcome(&record), Outcome::Ok);
    assert_eq!(record.tool_version, "1.2.3 (abc)");
    assert_eq!(record.retained_location, "run.json");
    assert_eq!(
        record.expected_tests,
        ["two_and_two", "a_wrong_sum_is_noticed"]
    );
    let written = fs::read_to_string(machine.0.join("out/run.json")).expect("the record");
    assert!(
        !written.contains(&machine.0.display().to_string()),
        "no local path"
    );
    assert_eq!(
        serde_json::from_str::<RunRecord>(&written).expect("a record"),
        record
    );
    let kit = fs::read_to_string(machine.0.join("kit.md")).expect("the kit");
    for words in [
        "# Sum 1.2.3 (abc) tool evidence kit",
        "| Adding | pass |",
        "noticed",
        "Slow with",
    ] {
        assert!(kit.contains(words), "{words}: {kit}");
    }

    let twice = ["a_wrong_sum_is_noticed", "a_wrong_sum_is_noticed"];
    let record = machine.ask(&twice, None).expect("a run");
    let ids: Vec<_> = record
        .results
        .iter()
        .map(|result| result.id.as_str())
        .collect();
    assert_eq!(ids, ["a_wrong_sum_is_noticed"]);
    assert_eq!(
        record.expected_tests.len(),
        2,
        "the record names what was left out"
    );
}

#[trace("FR-023-AC-4", "FR-023-AC-5")]
#[test]
fn tc_070_a_test_that_fails_or_says_nothing_never_passes() {
    let machine = Machine::new(
        "bad",
        "two_and_two) echo 'test result: FAILED. 0 passed; 1 failed;'; exit 101;;\n\
         *) echo 'test result: ok. 0 passed; 0 failed';;",
    );
    let record = machine.ask(&[], Some("kit.md")).expect("a run");
    let states: Vec<_> = record.results.iter().map(|result| result.status).collect();
    assert_eq!(states, [Status::Fail, Status::Error]);
    assert_eq!(outcome(&record), Outcome::Partial);
    let kit = fs::read_to_string(machine.0.join("kit.md")).expect("the kit");
    assert!(kit.contains("| Adding | fail |"), "{kit}");
    for case in ["two_and_two", "a_wrong_sum_is_noticed"] {
        let record = machine.ask(&[case], None).expect("a run");
        assert_eq!(outcome(&record), Outcome::Partial, "{case} alone");
    }
}

#[trace("FR-023-AC-2", "FR-023-AC-3")]
#[test]
fn tc_070_what_cannot_be_run_is_refused_before_a_test_starts() {
    let machine = Machine::new("refused", GOOD);
    assert_eq!(machine.refusal(&["three"], None), "unknown self-test three");
    fs::write(machine.0.join("taken.md"), "mine").expect("a file");
    std::os::unix::fs::symlink("nowhere", machine.0.join("link.md")).expect("a link");
    for kit in ["taken.md", "link.md", "out/run.json"] {
        assert!(
            machine.refusal(&[], Some(kit)).contains("name a new file"),
            "{kit}"
        );
    }
    assert_eq!(
        fs::read_to_string(machine.0.join("taken.md")).expect("the file"),
        "mine"
    );

    let runner = "cache/sum/selftest/v1.2.3/here/adds";
    machine.script(runner, "echo 'two_and_two: test'");
    let message = machine.refusal(&[], None);
    assert!(
        message.ends_with("does not hold the test a_wrong_sum_is_noticed"),
        "{message}"
    );
    fs::remove_file(machine.0.join(runner)).expect("removed");
    let message = machine.refusal(&[], None);
    for words in [
        "sum 1.2.3 on here",
        "https://example.org/sum-runner.tar.gz",
        "v1.2.3/here",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
}

#[trace("FR-023-AC-5")]
#[test]
fn tc_070_a_kit_that_cannot_be_made_leaves_the_record() {
    let machine = Machine::new("no_kit", GOOD);
    let mut sum = sum();
    sum.statements = &[];
    let request = Request {
        directory: machine.0.clone(),
        cache: "cache".into(),
        cases: Vec::new(),
        out: "run.json".into(),
        kit: Some("kit.md".into()),
    };
    let error = sum
        .run(&machine.0.join("sum"), &request)
        .expect_err("no kit");
    assert_eq!(error.outcome(), Outcome::Internal);
    assert!(
        error
            .to_string()
            .contains("no requirement row for criterion FR-001-AC-1")
    );
    assert!(machine.0.join("run.json").exists() && !machine.0.join("kit.md").exists());
}

#[trace("FR-023-AC-3")]
#[test]
fn tc_070_the_runners_are_found_by_the_tools_own_variable_first() {
    let cache = |set: &[(&str, &str)]| {
        let value = |name: &str| {
            set.iter()
                .find(|(own, _)| *own == name)
                .map(|(_, v)| (*v).into())
        };
        sum().cache(value).ok()
    };
    let (home, xdg, own) = (
        ("HOME", "/h"),
        ("XDG_CACHE_HOME", "/x"),
        ("SUM_SELFTEST_CACHE_DIR", "/o"),
    );
    assert_eq!(cache(&[home, xdg, own]), Some("/o".into()));
    assert_eq!(cache(&[home, xdg]), Some("/x".into()));
    assert_eq!(
        cache(&[home, ("XDG_CACHE_HOME", "")]),
        Some("/h/.cache".into())
    );
    assert_eq!(cache(&[]), None);
}

const SOURCE: &str = r#"
/// Words.
#[trace("FR-001-AC-1", "FR-001-AC-2")]
// #[trace("FR-009-AC-9")]
#[test]
fn good() {}

#[test]
fn untraced() {}

#[trace("FR-001")]
#[test]
fn whole() {}

#[trace("FR-001-AC-1")]
#[ignore = "slow"]
#[test]
fn ignored() {}

#[trace("FR-001-AC-1")]
fn helper() {}
"#;

#[trace("FR-024-AC-1")]
#[test]
fn tc_070_a_list_names_only_traced_tests_that_run() {
    let read = |list: &str| listed_tests(list, |_| Ok(SOURCE.to_owned()));
    let tests = read("# words\n\nadds good\n").expect("a list");
    assert_eq!(tests.len(), 1);
    assert_eq!(
        tests.first().map(|test| test.criteria.join(" ")),
        Some("FR-001-AC-1 FR-001-AC-2".into())
    );
    for (list, words) in [
        ("adds missing", "no traced test missing"),
        ("adds untraced", "no traced test untraced"),
        ("adds helper", "no traced test helper"),
        ("adds whole", "no acceptance criterion"),
        ("adds ignored", "is ignored"),
        ("adds good\nadds good", "listed twice"),
        ("adds", "is not `<target> <test>`"),
        ("# nothing", "names no test"),
    ] {
        let error = read(list).expect_err(list);
        assert!(error.contains(words), "{list}: {error}");
    }
}

#[trace("FR-024-AC-2")]
#[test]
fn tc_070_the_build_writes_what_the_run_needs() {
    let machine = Machine::new("embed", GOOD);
    let at = |path: &str, text: &str| {
        let path = machine.0.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, text).expect("written");
    };
    at("tests/adds.rs", SOURCE);
    at("list.txt", "adds good\n");
    let row = "| FR-001-AC-1 | One | Test |\n";
    at("spec/functional/FR-001.md", row);
    at("spec/validation/IU-001-intended-use.md", "Use \"it\".\n");
    let (list, tests, spec) = (
        machine.0.join("list.txt"),
        machine.0.join("tests"),
        machine.0.join("spec"),
    );
    let layout = Layout {
        list: &list,
        tests: &tests,
        spec: &spec,
        validation: "validation",
        anomalies: "anomalies",
    };
    let error = embed(&layout, &machine.0).expect_err("a criterion without a row");
    assert_eq!(error, "no requirement row for criterion FR-001-AC-2");
    at(
        "spec/functional/FR-001.md",
        &format!("{row}| FR-001-AC-2 | Two | Test |\n"),
    );
    embed(&layout, &machine.0).expect("written");
    let text = fs::read_to_string(machine.0.join("selftest.rs")).expect("the file");
    assert_eq!(
        text,
        "const SELFTEST_CASES: &[ix_cli_kit::evidence_kit::ShippedTest] = &[\n    \
         ix_cli_kit::evidence_kit::ShippedTest { target: \"adds\", id: \"good\", criteria: \
         &[\"FR-001-AC-1\", \"FR-001-AC-2\"] },\n];\n\
         const SELFTEST_STATEMENTS: &[(&str, &str)] = &[\n    (\"FR-001-AC-1\", \"One\"),\n    \
         (\"FR-001-AC-2\", \"Two\"),\n];\n\
         const SELFTEST_VALIDATION: &[(&str, &str)] = &[\n    \
         (\"spec/validation/IU-001-intended-use.md\", \"Use \\\"it\\\".\\n\"),\n];\n\
         const SELFTEST_ANOMALIES: &[(&str, &str)] = &[\n];\n"
    );
}
