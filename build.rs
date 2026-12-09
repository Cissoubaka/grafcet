// Records the version date shown in the "À propos" window.
// Uses GRAFCET_DATE if set, else the date of the last git commit, else the build date.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rerun-if-env-changed=GRAFCET_DATE");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");
    let date = std::env::var("GRAFCET_DATE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(git_date)
        .unwrap_or_else(build_date);
    println!("cargo:rustc-env=GRAFCET_DATE={}", date.trim());
}

fn git_date() -> Option<String> {
    let out = Command::new("git").args(["log", "-1", "--format=%cd", "--date=format:%d/%m/%Y"]).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !s.trim().is_empty()).then(|| s.trim().to_string())
}

fn build_date() -> String {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:02}/{:02}/{}", d, m, y)
}
