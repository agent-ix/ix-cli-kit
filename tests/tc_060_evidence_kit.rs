// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! TC-060: the run record type and the tool evidence kit.
#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "in a test, a panic is the failure report"
)]

use std::collections::{BTreeMap, BTreeSet};

use ix_cli_kit::evidence_kit::{
    AnomalySet, CaseResult, DocumentSource, Function, KitError, RunRecord, ShippedTest, Status,
    Tool, ValidationInputs, check_functions, criterion_statements, parse_functions, render,
    wording_findings,
};
use ix_trace_rs::trace;

const SHIPPED: &[ShippedTest<'static>] = &[
    ShippedTest {
        target: "tc_probe",
        id: "states_version",
        criteria: &["FR-900-AC-1"],
    },
    ShippedTest {
        target: "tc_probe",
        id: "notices_wrong_version",
        criteria: &["FR-900-AC-2"],
    },
];

const LIST: &str = r#"[{
  "name": "Version",
  "use": "State the installed release.",
  "wrongResult": "Evidence is attributed to another release.",
  "noticed": "Compare the version with the installed release.",
  "tests": [
    {"name": "states_version", "checks": "The version is printed.",
     "criteria": [{"id": "FR-900-AC-1", "checked": "The version is printed.", "notChecked": ""}]},
    {"name": "notices_wrong_version", "checks": "A wrong version is seen.",
     "fault": "The version printed.",
     "criteria": [{"id": "FR-900-AC-2", "checked": "", "notChecked": "All of it."}]}
  ]
}]"#;

fn functions() -> Vec<Function> {
    parse_functions(LIST).expect("the list parses")
}

fn statements() -> BTreeMap<String, String> {
    ["FR-900-AC-1", "FR-900-AC-2"]
        .iter()
        .map(|id| ((*id).to_owned(), format!("Statement of {id}.")))
        .collect()
}

fn tool(name: &'static str) -> Tool<'static> {
    Tool {
        name,
        program: name,
        program_variable: "PROBE_PROGRAM",
        guide_url: "https://example.invalid/guide",
        defect_note: "No maintained defect list is published.",
        limits: &["The tests run on Linux only."],
    }
}

fn document(path: &str, raw: &str) -> DocumentSource {
    DocumentSource {
        path: path.to_owned(),
        raw: raw.to_owned(),
    }
}

fn record(results: &[(&str, Status)]) -> RunRecord {
    RunRecord {
        schema_version: 1,
        tool: "probe".to_owned(),
        tool_version: "9.8.7".to_owned(),
        os: "linux".to_owned(),
        architecture: "x86_64".to_owned(),
        suite: "SELFTEST".to_owned(),
        timestamp: "2026-01-02T03:04:05Z".to_owned(),
        results: results
            .iter()
            .map(|(id, status)| CaseResult {
                id: (*id).to_owned(),
                status: *status,
                criteria: Vec::new(),
                detail: String::new(),
                stderr: String::new(),
            })
            .collect(),
        expected_tests: SHIPPED.iter().map(|test| test.id.to_owned()).collect(),
        retained_location: "selftest.json".to_owned(),
        validation_inputs: ValidationInputs {
            provided: true,
            documents: vec![
                document(
                    "validation/IU-001-intended-use.md",
                    "---\nid: IU-001\n---\n# Intended use\n\nRecord [facts](x.md).\n",
                ),
                document("FRR-001.md", "# A feature risk rating\n"),
            ],
        },
        anomaly_set: AnomalySet {
            provided: true,
            producer_version: "9.8.7".to_owned(),
            documents: vec![document("index.md", "# The index\n")],
        },
    }
}

fn kit_of(name: &'static str, record: &RunRecord) -> String {
    render(&tool(name), record, &functions(), SHIPPED, &statements()).expect("the kit renders")
}

fn kit(results: &[(&str, Status)]) -> String {
    kit_of("probe", &record(results))
}

fn holds(kit: &str, part: &str) {
    assert!(kit.contains(part), "{part} is absent from {kit}");
}

#[trace("FR-019-AC-1")]
#[test]
fn tc_060_record_round_trip_has_the_declared_members() {
    let mut written = record(&[]);
    written.results = [
        Status::Pass,
        Status::Fail,
        Status::Error,
        Status::NotExecuted,
    ]
    .into_iter()
    .map(|status| CaseResult {
        id: "a".to_owned(),
        status,
        criteria: vec!["FR-900-AC-1".to_owned()],
        detail: String::new(),
        stderr: String::new(),
    })
    .collect();
    let json = serde_json::to_value(&written).expect("serialises");
    let members = |value: &serde_json::Value| {
        value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let named = |names: &str| names.split(' ').map(str::to_owned).collect::<BTreeSet<_>>();
    assert_eq!(
        members(&json),
        named(
            "schemaVersion tool toolVersion os architecture suite timestamp results \
             expectedTests retainedLocation validationInputs anomalySet"
        )
    );
    assert_eq!(
        members(&json["results"][0]),
        named("id status criteria detail stderr")
    );
    assert_eq!(
        members(&json["validationInputs"]),
        named("provided documents")
    );
    assert_eq!(
        members(&json["anomalySet"]),
        named("provided producerVersion documents")
    );
    assert_eq!(
        members(&json["anomalySet"]["documents"][0]),
        named("path raw")
    );
    let words = (0..4)
        .map(|i| json["results"][i]["status"].as_str().expect("a word"))
        .collect::<Vec<_>>();
    assert_eq!(words, ["pass", "fail", "error", "not-executed"]);
    let read: RunRecord = serde_json::from_value(json.clone()).expect("reads");
    assert_eq!(read, written);
}

#[trace("FR-019-AC-2")]
#[test]
fn tc_060_record_reading_rules() {
    let written = record(&[]);
    let json = serde_json::to_value(&written).expect("serialises");

    let mut extra = json.clone();
    extra["extra"] = 1.into();
    assert!(serde_json::from_value::<RunRecord>(extra).is_err());

    let mut older = json;
    older
        .as_object_mut()
        .expect("an object")
        .remove("expectedTests")
        .expect("the member is written");
    let read: RunRecord = serde_json::from_value(older).expect("reads without expectedTests");
    assert_eq!(read.expected_tests, Vec::<String>::new());
}

#[trace("FR-020-AC-1")]
#[test]
fn tc_060_function_list_faults_are_refused_by_name() {
    check_functions(&functions(), SHIPPED).expect("the list is sound");
    let refused = |change: &dyn Fn(&mut Vec<Function>), shipped: &[ShippedTest], name: &str| {
        let mut list = functions();
        change(&mut list);
        let error = check_functions(&list, shipped).expect_err(name).to_string();
        assert!(error.contains(name), "{error} does not name {name}");
    };
    let mut more = SHIPPED.to_vec();
    more.push(ShippedTest {
        target: "tc_probe",
        id: "unclaimed_test",
        criteria: &[],
    });
    refused(&|_| {}, &more, "unclaimed_test");
    refused(
        &|list| {
            let mut again = list[0].clone();
            again.name = "Again".to_owned();
            list.push(again);
        },
        SHIPPED,
        "states_version",
    );
    refused(&|_| {}, &SHIPPED[..1], "notices_wrong_version");
    refused(
        &|list| list[0].tests.retain(|t| t.fault.is_some()),
        SHIPPED,
        "Version",
    );
    refused(
        &|list| list[0].tests.retain(|t| t.fault.is_none()),
        SHIPPED,
        "Version",
    );
    refused(
        &|list| list[0].tests[0].criteria[0].id = "FR-900-AC-9".to_owned(),
        SHIPPED,
        "states_version",
    );
    refused(
        &|list| list[0].tests[0].criteria[0].checked.clear(),
        SHIPPED,
        "FR-900-AC-1",
    );
    refused(
        &|list| list[0].tests[0].checks = "two\nlines".to_owned(),
        SHIPPED,
        "two",
    );
    refused(
        &|list| list[0].tests[0].checks = "a | pipe".to_owned(),
        SHIPPED,
        "pipe",
    );
    let mut escaped = functions();
    escaped[0].tests[0].checks = "a \\| pipe".to_owned();
    check_functions(&escaped, SHIPPED).expect("an escaped pipe is kept");
    assert!(matches!(
        parse_functions(r#"[{"extra": 1}]"#),
        Err(KitError::FunctionList(_))
    ));
}

#[trace("FR-020-AC-2")]
#[test]
fn tc_060_function_result_table() {
    use Status::{Error, Fail, NotExecuted, Pass};
    let cases: &[(&[Status], &str)] = &[
        (&[Pass, Pass], "pass"),
        (&[Fail, Pass], "fail"),
        (&[Error, Pass], "fail"),
        (&[Pass, Fail], "fail"),
        (&[NotExecuted, Fail], "fail"),
        (&[Pass, NotExecuted], "not run"),
        (&[Pass], "not run"),
        (&[], "not run"),
    ];
    for (statuses, expected) in cases {
        let results = SHIPPED
            .iter()
            .zip(*statuses)
            .map(|(test, status)| (test.id, *status))
            .collect::<Vec<_>>();
        holds(&kit(&results), &format!("| Version | {expected} |\n"));
    }
}

#[trace("FR-020-AC-3")]
#[test]
fn tc_060_kit_states_run_functions_and_faults() {
    let shown = kit(&[
        ("states_version", Status::Pass),
        ("notices_wrong_version", Status::Pass),
    ]);
    for part in [
        "| Tool | probe |",
        "| Version | 9.8.7 |",
        "| Operating system | linux |",
        "| Architecture | x86_64 |",
        "| Run time | 2026-01-02T03:04:05Z |",
        "| Run record | selftest.json |",
        "- Intended use: State the installed release.",
        "- What a wrong result could cause: Evidence is attributed to another release.",
        "- How it would be noticed: Compare the version with the installed release.",
        "| `states_version` | The version is printed. | pass |",
        "| `notices_wrong_version` | The version printed. | A wrong version is seen. | noticed |",
    ] {
        holds(&shown, part);
    }
    holds(
        &kit(&[("notices_wrong_version", Status::Fail)]),
        "| A wrong version is seen. | not noticed |",
    );
    holds(&kit(&[]), "| A wrong version is seen. | not run |");
}

#[trace("FR-020-AC-4")]
#[test]
fn tc_060_result_stands_only_beside_a_checked_part() {
    let shown = kit(&[
        ("states_version", Status::Pass),
        ("notices_wrong_version", Status::Pass),
    ]);
    holds(
        &shown,
        "| FR-900-AC-1 | Statement of FR-900-AC-1. | The version is printed. | pass | none | `states_version` |",
    );
    holds(
        &shown,
        "| FR-900-AC-2 | Statement of FR-900-AC-2. | none | not checked | All of it. | `notices_wrong_version` |",
    );
}

#[trace("FR-020-AC-5")]
#[test]
fn tc_060_fixed_parts_are_present_and_entries_blank() {
    let shown = kit(&[]);
    for part in [
        "### Intended use\n\nRecord facts.",
        "No maintained defect list is published.",
        "an empty set does not mean that none are known",
        "ask the supplier for the defects open at version 9.8.7",
        "This program embeds no known-defect record.",
        "probe selftest --run --out selftest.json --kit kit.md",
        "PROBE_PROGRAM=\"$PWD/faulted\" \"$runners/tc_probe\" --exact states_version notices_wrong_version",
        "### IEC 61508 off-line support tool class",
        "### ISO 26262 tool confidence level",
        "### DO-330 tool qualification level",
        "<https://61508.org/",
        "<https://wwwbroy.in.tum.de/",
        "<https://www.rapitasystems.com/do-330>",
        "## Limits",
        "No structural coverage of probe",
        "- The tests run on Linux only.",
    ] {
        holds(&shown, part);
    }
    assert!(!shown.contains("feature risk rating"), "{shown}");
    assert!(!shown.contains("# The index"), "{shown}");
    let tables = shown
        .split("| Entry | Assessor's answer |\n| --- | --- |\n")
        .skip(1)
        .collect::<Vec<_>>();
    assert_eq!(tables.len(), 3);
    for table in tables {
        for row in table.lines().take_while(|line| line.starts_with('|')) {
            assert!(row.ends_with("| |"), "an entry is filled in: {row}");
        }
    }

    let mut defective = record(&[]);
    defective
        .anomaly_set
        .documents
        .push(document("AN-001.md", "# A recorded defect\n"));
    let shown = kit_of("probe", &defective);
    holds(&shown, "# A recorded defect");
    assert!(!shown.contains("embeds no known-defect record"), "{shown}");

    let mut without = record(&[]);
    without.validation_inputs.documents.remove(0);
    let refused = render(
        &tool("probe"),
        &without,
        &functions(),
        SHIPPED,
        &statements(),
    );
    assert!(matches!(refused, Err(KitError::NoIntendedUse)));
}

#[trace("FR-020-AC-6")]
#[test]
fn tc_060_a_kit_names_only_its_own_tool() {
    // Real consumers' names, so that one left in the fixed text is seen.
    let names = ["quoin", "quire-cli", "engineering-assurance"];
    for own in names {
        let mut run = record(&[]);
        own.clone_into(&mut run.tool);
        let shown = kit_of(own, &run);
        holds(&shown, own);
        let lower = shown.to_lowercase();
        for other in names.into_iter().filter(|other| *other != own) {
            assert!(!lower.contains(other), "{own} names {other}: {shown}");
        }
        assert!(!shown.contains("{tool}"), "{shown}");
    }
}

#[trace("FR-020-AC-7")]
#[test]
fn tc_060_wording_findings() {
    for said in [
        "The tool is certified.",
        "A Qualified tool",
        "see clause 7.4",
        "(Table 3)",
        "Annex D.1 applies",
        "Table A-1",
        "see sub-clause 7.4",
        "Sub-clauses 4 and 5",
        "Annexes A and B",
    ] {
        assert!(!wording_findings(said).is_empty(), "{said} is not reported");
    }
    let clean = "Each table a tool prints. Tool qualification level. The annex is free.";
    assert_eq!(wording_findings(clean), Vec::<String>::new());
    assert_eq!(wording_findings(&kit(&[])), Vec::<String>::new());
}

#[trace("FR-020-AC-8")]
#[test]
fn tc_060_criterion_statements_from_requirement_tables() {
    let spec = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("tc_060_spec");
    let functional = spec.join("functional");
    std::fs::create_dir_all(&functional).expect("a directory");
    let rows = |text: &str| std::fs::write(functional.join("FR-900.md"), text).expect("written");
    rows(
        "| ID | Criteria | Verification |\n| --- | --- | --- |\n\
         | FR-900-AC-1 | Given a \\| pipe, it holds. | Test |\n\
         | FR-900-AC-2 | Not asked. | Test |\n",
    );
    let ids = BTreeSet::from(["FR-900-AC-1".to_owned()]);
    assert_eq!(
        criterion_statements(&spec, &ids).expect("found"),
        BTreeMap::from([(
            "FR-900-AC-1".to_owned(),
            "Given a \\| pipe, it holds.".to_owned()
        )])
    );
    let absent = BTreeSet::from(["FR-900-AC-3".to_owned()]);
    assert!(matches!(
        criterion_statements(&spec, &absent),
        Err(KitError::NoStatement(id)) if id == "FR-900-AC-3"
    ));
    rows("| FR-900-AC-1 | One. | Test |\n| FR-900-AC-1 | Two. | Test |\n");
    assert!(matches!(
        criterion_statements(&spec, &ids),
        Err(KitError::TwoRows(id)) if id == "FR-900-AC-1"
    ));
    rows(
        "| ID | Constraint | Type | Validation |\n| --- | --- | --- | --- |\n\
         | FR-900-CON-1 | Reads no network. | Safety | Test |\n",
    );
    let constraint = BTreeSet::from(["FR-900-CON-1".to_owned()]);
    assert_eq!(
        criterion_statements(&spec, &constraint).expect("found"),
        BTreeMap::from([("FR-900-CON-1".to_owned(), "Reads no network.".to_owned())])
    );

    let mut broken = statements();
    broken.insert("FR-900-AC-1".to_owned(), "One | Safety".to_owned());
    assert!(matches!(
        render(&tool("probe"), &record(&[]), &functions(), SHIPPED, &broken),
        Err(KitError::TableText(text)) if text == "One | Safety"
    ));
}
