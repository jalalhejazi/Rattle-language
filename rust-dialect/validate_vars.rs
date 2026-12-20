// Program 4, Rust dialect: checks the 25 variables of every stage (8 × 25 = 200 values).
// Reads a folder of Azure DevOps variable templates, one <stage>.yml per stage.
// No proofs here. check_scaling, peak_cpu and check_prod_hygiene are copied line for
// line from src/variables.rt, the proved half.
//
//   rustc --edition 2021 -O rust-dialect/validate_vars.rs -o vv
//   ./vv pipelines/program4/vars
//
// Exit codes: 0 = pass, 1 = guardrail failure, 2 = unreadable input.

use std::{collections::BTreeMap, env, fs, path::Path, process};

const STAGES: [&str; 8] = ["build", "dev", "test", "stage", "prod-01", "prod-02", "prod-03", "prod-04"];
// Region names are anonymised. prod-04 runs in a separate sovereign cloud.
const SOVEREIGN: &str = "prod-04";
const SOVEREIGN_DOMAIN: &str = ".demo-sovereign.example";
const NAMES: [&str; 25] = [
    "ApiBaseUrl", "FrontEndUrl", "CdnHost", "LogLevel", "ReplicaCount",
    "MinReplicas", "MaxReplicas", "CpuLimitMilli", "MemoryLimitMi", "HealthCheckPath",
    "TimeoutSeconds", "RetryCount", "CacheTtlSeconds", "FeatureNewCheckout", "FeatureDarkMode",
    "FeatureBetaReports", "AzureRegion", "ServiceConnection", "KeyVaultName", "SqlServerName",
    "StorageAccount", "AppInsightsName", "MaintenanceWindowUtc", "DbPassword", "ApiKey",
];
const SECRETS: [&str; 2] = ["DbPassword", "ApiKey"];
const ENDPOINTS: [&str; 3] = ["ApiBaseUrl", "FrontEndUrl", "CdnHost"];

type Vars = BTreeMap<String, String>;

// ---- Same logic as src/variables.rt ------------------------------------------
fn check_scaling(min: u8, max: u8, replicas: u8) -> u8 {
    if min < 1 {
        1
    } else if max < min || max > 20 {
        2
    } else if replicas < min || replicas > max {
        3
    } else {
        0
    }
}

fn peak_cpu(max: u8, cpu_milli: u16) -> u32 {
    (max as u32) * (cpu_milli as u32)
}

fn check_prod_hygiene(is_prod: bool, log_debug: bool, beta_on: bool) -> u8 {
    if is_prod && log_debug {
        1
    } else if is_prod && beta_on {
        2
    } else {
        0
    }
}
// -------------------------------------------------------------------------------

/// Parses the subset of a variable template the generator writes:
/// `- name: X` followed by `  value: 'Y'`.
fn parse_vars(text: &str, file: &str) -> Result<Vars, String> {
    let mut vars = Vars::new();
    let mut pending: Option<String> = None;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line == "variables:" {
            continue;
        }
        if let Some(name) = line.strip_prefix("- name:") {
            pending = Some(name.trim().to_string());
        } else if let Some(v) = line.strip_prefix("value:") {
            let name = pending.take().ok_or(format!("{file}:{}: value without a name", i + 1))?;
            let v = v.trim().trim_matches('\'').to_string();
            if vars.insert(name.clone(), v).is_some() {
                return Err(format!("{file}:{}: {name} defined twice", i + 1));
            }
        } else {
            return Err(format!("{file}:{}: unexpected line '{line}'", i + 1));
        }
    }
    Ok(vars)
}

fn is_reference(v: &str) -> bool {
    v.len() > 3
        && v.starts_with("$(")
        && v.ends_with(')')
        && v[2..v.len() - 1].chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

fn num<T: std::str::FromStr>(vars: &Vars, k: &str) -> Option<T> {
    vars.get(k).and_then(|v| v.parse().ok())
}

struct Report { fails: Vec<String>, plan: Vec<String>, checked: usize }

fn validate(all: &BTreeMap<&str, Vars>) -> Report {
    let mut r = Report { fails: vec![], plan: vec![], checked: 0 };
    for st in STAGES {
        let Some(vars) = all.get(st) else {
            r.fails.push(format!("{st}.yml: missing file"));
            continue;
        };
        let f = |rule: &str, msg: String| format!("{st}.yml: {rule} {msg}");
        r.checked += vars.len();

        // V1: exactly the 25 agreed names, in every stage.
        for n in NAMES {
            if !vars.contains_key(n) {
                r.fails.push(f("V1", format!("missing {n}")));
            }
        }
        for k in vars.keys() {
            if !NAMES.contains(&k.as_str()) {
                r.fails.push(f("V1", format!("unknown variable {k}")));
            }
        }

        // V2: secrets are $(...) references, never values.
        for s in SECRETS {
            if let Some(v) = vars.get(s) {
                if !is_reference(v) {
                    r.fails.push(f("V2", format!("{s} holds a plain value; use a $(...) secret reference")));
                }
            }
        }

        // V3: scaling and resource ranges, via the proved verdict function.
        let (min, max, rep) = (num::<u8>(vars, "MinReplicas"), num::<u8>(vars, "MaxReplicas"), num::<u8>(vars, "ReplicaCount"));
        match (min, max, rep) {
            (Some(lo), Some(hi), Some(n)) => match check_scaling(lo, hi, n) {
                0 => {}
                1 => r.fails.push(f("V3", format!("MinReplicas {lo} is below 1"))),
                2 => r.fails.push(f("V3", format!("MaxReplicas {hi} must be ≥ MinReplicas {lo} and ≤ 20"))),
                _ => r.fails.push(f("V3", format!("ReplicaCount {n} is outside MinReplicas..MaxReplicas ({lo}..{hi})"))),
            },
            _ => r.fails.push(f("V3", "MinReplicas, MaxReplicas and ReplicaCount must be whole numbers 0–255".into())),
        }
        let cpu = num::<u16>(vars, "CpuLimitMilli");
        if !matches!(cpu, Some(250..=4000)) {
            r.fails.push(f("V3", "CpuLimitMilli must be 250–4000".into()));
        }
        if !matches!(num::<u16>(vars, "TimeoutSeconds"), Some(5..=120)) {
            r.fails.push(f("V3", "TimeoutSeconds must be 5–120".into()));
        }
        if !matches!(num::<u8>(vars, "RetryCount"), Some(0..=10)) {
            r.fails.push(f("V3", "RetryCount must be 0–10".into()));
        }

        // V4: production hygiene, via the proved verdict function.
        let prod = st.starts_with("prod-");
        let debug = vars.get("LogLevel").is_some_and(|v| v == "Debug");
        let beta = vars.get("FeatureBetaReports").is_some_and(|v| v == "true");
        match check_prod_hygiene(prod, debug, beta) {
            0 => {}
            1 => r.fails.push(f("V4", "LogLevel is Debug in production".into())),
            _ => r.fails.push(f("V4", "FeatureBetaReports is on in production".into())),
        }

        // V5: no environment bleed. Endpoints name their own stage; the sovereign cloud stays separate.
        if prod {
            let sov = st == SOVEREIGN;
            for k in ENDPOINTS {
                if let Some(v) = vars.get(k) {
                    let host = v.trim_start_matches("https://");
                    if !host.contains(&format!(".{st}.")) {
                        r.fails.push(f("V5", format!("{k} {v} does not point at {st}")));
                    } else if sov != host.ends_with(SOVEREIGN_DOMAIN) {
                        r.fails.push(f("V5", format!("{k} {v} is in the wrong cloud for {st}")));
                    }
                }
            }
            let region_sov = vars.get("AzureRegion").is_some_and(|v| v.starts_with("sovereign-"));
            let conn_sov = vars.get("ServiceConnection").is_some_and(|v| v == "sc-demo-sovereign");
            if region_sov != sov || conn_sov != sov {
                r.fails.push(f("V5", format!("AzureRegion and ServiceConnection must match the cloud (sovereign only for {SOVEREIGN})")));
            }
        }

        if let (Some(lo), Some(hi), Some(n), Some(c)) = (min, max, rep, cpu) {
            if prod && check_scaling(lo, hi, n) == 0 && c <= 4000 {
                r.plan.push(format!(
                    "{st:<8} replicas {n} ({lo}..{hi})  peak CPU {} m  LogLevel {}",
                    peak_cpu(hi, c),
                    vars.get("LogLevel").map_or("?", |s| s.as_str())
                ));
            }
        }
    }
    r
}

fn load(dir: &str) -> Result<BTreeMap<&'static str, Vars>, String> {
    let mut all = BTreeMap::new();
    for st in STAGES {
        let p = Path::new(dir).join(format!("{st}.yml"));
        if let Ok(text) = fs::read_to_string(&p) {
            all.insert(st, parse_vars(&text, &format!("{st}.yml"))?);
        }
    }
    if all.is_empty() {
        return Err(format!("{dir}: no <stage>.yml files found"));
    }
    Ok(all)
}

fn main() {
    let dir = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: vv <folder with <stage>.yml files>");
        process::exit(2)
    });
    let all = load(&dir).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(2)
    });
    let r = validate(&all);
    if r.fails.is_empty() {
        println!("PASS  {dir} ({} stages × {} variables = {} checked)", STAGES.len(), NAMES.len(), r.checked);
        for p in &r.plan {
            println!("      plan  {p}");
        }
    } else {
        for f in &r.fails {
            println!("FAIL  {dir}: {f}");
        }
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Run the tests from the repo root, or set DEMO_ROOT (the Docker command sets /src).
    fn good() -> BTreeMap<&'static str, Vars> {
        let root = std::env::var("DEMO_ROOT").unwrap_or_else(|_| ".".to_string());
        load(&format!("{root}/pipelines/program4/vars")).unwrap()
    }
    fn fails(all: &BTreeMap<&str, Vars>) -> String {
        validate(all).fails.join("\n")
    }
    fn set(all: &mut BTreeMap<&'static str, Vars>, st: &str, k: &str, v: &str) {
        all.get_mut(st).unwrap().insert(k.to_string(), v.to_string());
    }

    #[test]
    fn good_set_passes_with_200_values() {
        let r = validate(&good());
        assert!(r.fails.is_empty(), "{}", r.fails.join("\n"));
        assert_eq!(r.checked, 200);
        assert_eq!(r.plan.len(), 4);
    }
    #[test]
    fn missing_variable_is_v1() {
        let mut a = good();
        a.get_mut("prod-03").unwrap().remove("CacheTtlSeconds");
        assert!(fails(&a).contains("prod-03.yml: V1 missing CacheTtlSeconds"));
    }
    #[test]
    fn extra_variable_is_v1() {
        let mut a = good();
        set(&mut a, "dev", "Colour", "blue");
        assert!(fails(&a).contains("V1 unknown variable Colour"));
    }
    #[test]
    fn plaintext_secret_is_v2() {
        let mut a = good();
        set(&mut a, "test", "DbPassword", "plaintext-demo-value");
        assert!(fails(&a).contains("test.yml: V2 DbPassword"));
    }
    #[test]
    fn replicas_above_max_is_v3() {
        let mut a = good();
        set(&mut a, "prod-04", "ReplicaCount", "30");
        assert!(fails(&a).contains("prod-04.yml: V3 ReplicaCount 30"));
    }
    #[test]
    fn max_above_20_is_v3() {
        let mut a = good();
        set(&mut a, "prod-01", "MaxReplicas", "21");
        assert!(fails(&a).contains("V3 MaxReplicas 21"));
    }
    #[test]
    fn debug_in_prod_is_v4_but_fine_in_dev() {
        let mut a = good();
        set(&mut a, "prod-02", "LogLevel", "Debug");
        set(&mut a, "dev", "LogLevel", "Debug");
        let f = fails(&a);
        assert!(f.contains("prod-02.yml: V4 LogLevel is Debug"));
        assert!(!f.contains("dev.yml"));
    }
    #[test]
    fn beta_in_prod_is_v4() {
        let mut a = good();
        set(&mut a, "prod-03", "FeatureBetaReports", "true");
        assert!(fails(&a).contains("prod-03.yml: V4 FeatureBetaReports"));
    }
    #[test]
    fn stage_url_in_prod_is_v5() {
        let mut a = good();
        set(&mut a, "prod-01", "ApiBaseUrl", "https://api.stage.demo.example");
        assert!(fails(&a).contains("prod-01.yml: V5 ApiBaseUrl"));
    }
    #[test]
    fn sovereign_stage_on_global_domain_is_v5() {
        let mut a = good();
        set(&mut a, "prod-04", "FrontEndUrl", "https://app.prod-04.demo.example");
        assert!(fails(&a).contains("prod-04.yml: V5 FrontEndUrl https://app.prod-04.demo.example is in the wrong cloud"));
    }
    #[test]
    fn global_stage_with_sovereign_connection_is_v5() {
        let mut a = good();
        set(&mut a, "prod-02", "ServiceConnection", "sc-demo-sovereign");
        assert!(fails(&a).contains("prod-02.yml: V5 AzureRegion and ServiceConnection"));
    }
    #[test]
    fn reference_shapes() {
        assert!(is_reference("$(DbPassword)"));
        assert!(is_reference("$(kv-demo.ApiKey)"));
        assert!(!is_reference("$()"));
        assert!(!is_reference("$(a b)"));
        assert!(!is_reference("hunter2"));
    }
    #[test]
    fn check_scaling_contract_holds_for_every_u8_input() {
        // All 256³ = 16 777 216 inputs: possible for u8, impossible for u32.
        // That limit is where the Rattle proof takes over from testing.
        for lo in 0..=255u8 {
            for hi in 0..=255u8 {
                for n in 0..=255u8 {
                    let v = check_scaling(lo, hi, n);
                    assert!(v <= 3);
                    if v == 0 {
                        assert!(1 <= lo && lo <= hi && hi <= 20 && lo <= n && n <= hi);
                    }
                }
            }
        }
    }
    #[test]
    fn peak_cpu_stays_in_range_under_its_requires() {
        for hi in 0..=20u8 {
            for c in 0..=4000u16 {
                assert!(peak_cpu(hi, c) <= 80_000);
            }
        }
    }
    #[test]
    fn hygiene_contract_holds_for_all_8_inputs() {
        for b in 0..8u8 {
            let (p, d, beta) = (b & 1 != 0, b & 2 != 0, b & 4 != 0);
            if check_prod_hygiene(p, d, beta) == 0 && p {
                assert!(!d && !beta);
            }
        }
    }
}
