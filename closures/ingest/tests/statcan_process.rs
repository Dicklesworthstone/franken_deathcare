//! Native publisher-shaped fixtures through the executable; these are not live captures.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn inputs() -> PathBuf {
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let seq = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = base.join(format!("statcan-process-{}-{seq}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("wds.json"), br#"[{"status":"SUCCESS","object":{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"2026-05-03T08:30","frequencyCode":2}}]"#).unwrap();
    fs::write(dir.join("table.csv"), concat!(
        "REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n",
        "2026-05-02,Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v1,1.1.1,0,,p,,0\n",
        "2026-05-02,Ontario,2021A000235,65 years and over,Both sexes,Number,223,units,0,v2,1.2.1,,x,,,0\n",
    )).unwrap();
    dir
}

fn run(dir: &Path, as_of: &str, gate: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command
        .args(["statcan-read", "--metadata"])
        .arg(dir.join("wds.json"))
        .arg("--data")
        .arg(dir.join("table.csv"))
        .args(["--as-of", as_of]);
    if gate {
        command.arg("--gate-eligible");
    }
    command.output().unwrap()
}

#[test]
fn native_read_repeats_exactly_and_stale_scoring_refuses_without_partial_rows() {
    let dir = inputs();
    let original = fs::read(dir.join("table.csv")).unwrap();
    let boundary = run(&dir, "2026-06-16", false);
    assert_eq!(
        boundary.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&boundary.stderr)
    );
    assert_eq!(run(&dir, "2026-06-16", false).stdout, boundary.stdout);
    let text = String::from_utf8(boundary.stdout).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert!(text.contains("\"freshness_state\":\"Current\""));
    assert!(text.contains("\"status\":\"observed\",\"count\":0"));
    assert!(text.contains("\"status\":\"suppressed\",\"count\":null"));
    let stale = run(&dir, "2026-06-17", false);
    assert_eq!(stale.status.code(), Some(4));
    assert!(
        String::from_utf8(stale.stdout)
            .unwrap()
            .contains("\"silent_days\":46")
    );
    let gated = run(&dir, "2026-06-17", true);
    assert_eq!(gated.status.code(), Some(6));
    assert!(gated.stdout.is_empty());
    assert!(
        String::from_utf8(gated.stderr)
            .unwrap()
            .contains("FDCARE-REF-234")
    );
    assert_eq!(fs::read(dir.join("table.csv")).unwrap(), original);
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        2,
        "native reader is read-only"
    );
}

#[test]
fn bad_later_cell_or_moved_cube_refuses_the_entire_native_export() {
    let dir = inputs();
    let table = fs::read_to_string(dir.join("table.csv")).unwrap();
    fs::write(dir.join("table.csv"), table.replace(",,x,,,", ",7,x,,,")).unwrap();
    let bad = run(&dir, "2026-06-16", false);
    assert_eq!(bad.status.code(), Some(8));
    assert!(
        bad.stdout.is_empty(),
        "no valid prefix may escape a refused batch"
    );
    assert!(
        String::from_utf8(bad.stderr)
            .unwrap()
            .contains("FDCARE-REF-251")
    );
    fs::write(dir.join("table.csv"), table).unwrap();
    let metadata = fs::read_to_string(dir.join("wds.json")).unwrap();
    fs::write(
        dir.join("wds.json"),
        metadata.replace("13100768", "13100783"),
    )
    .unwrap();
    let moved = run(&dir, "2026-06-16", false);
    assert_eq!(moved.status.code(), Some(3));
    assert!(moved.stdout.is_empty());
    assert!(
        String::from_utf8(moved.stderr)
            .unwrap()
            .contains("FDCARE-REF-250")
    );
}
