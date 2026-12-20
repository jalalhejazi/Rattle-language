#!/usr/bin/env python3
"""Program 4: generate 25 random demo variables for each of the 8 stages.

Random but reproducible: the same --seed always gives the same files.
Writes Azure DevOps variable templates:
  pipelines/program4/vars/<stage>.yml            the good set
  pipelines/program4/samples/<fault>/<stage>.yml the good set with one deliberate fault

All names, hosts and values are demo data. Secrets are never values: they are
$(...) references to a variable group or Key Vault.
"""
import argparse, copy, pathlib, random, shutil

STAGES = ["build", "dev", "test", "stage", "prod-01", "prod-02", "prod-03", "prod-04"]
NAMES = [
    "ApiBaseUrl", "FrontEndUrl", "CdnHost", "LogLevel", "ReplicaCount",
    "MinReplicas", "MaxReplicas", "CpuLimitMilli", "MemoryLimitMi", "HealthCheckPath",
    "TimeoutSeconds", "RetryCount", "CacheTtlSeconds", "FeatureNewCheckout", "FeatureDarkMode",
    "FeatureBetaReports", "AzureRegion", "ServiceConnection", "KeyVaultName", "SqlServerName",
    "StorageAccount", "AppInsightsName", "MaintenanceWindowUtc", "DbPassword", "ApiKey",
]
# Anonymised: production regions are numbered, and prod-04 runs in a separate sovereign cloud.
REGION = {"prod-01": "region-01", "prod-02": "region-02", "prod-03": "region-03", "prod-04": "sovereign-region-01"}
SOVEREIGN = "prod-04"

def stage_vars(rng, st):
    prod = st.startswith("prod-")
    sov = st == SOVEREIGN
    dom = "demo-sovereign.example" if sov else "demo.example"
    lo = rng.randint(2, 4) if prod else 1
    hi = lo + rng.randint(2, 8)
    v = {
        "ApiBaseUrl": f"https://api.{st}.{dom}",
        "FrontEndUrl": f"https://app.{st}.{dom}",
        "CdnHost": f"cdn.{st}.{dom}",
        "LogLevel": rng.choice(["Warning", "Information"] if prod else ["Debug", "Information"]),
        "ReplicaCount": rng.randint(lo, hi),
        "MinReplicas": lo,
        "MaxReplicas": hi,
        "CpuLimitMilli": rng.choice([250, 500, 1000, 2000]),
        "MemoryLimitMi": rng.choice([512, 1024, 2048, 4096]),
        "HealthCheckPath": rng.choice(["/health", "/healthz"]),
        "TimeoutSeconds": rng.randint(10, 60),
        "RetryCount": rng.randint(1, 5),
        "CacheTtlSeconds": rng.choice([60, 300, 900, 3600]),
        "FeatureNewCheckout": rng.choice([True, False]),
        "FeatureDarkMode": rng.choice([True, False]),
        "FeatureBetaReports": False if prod else rng.choice([True, False]),
        "AzureRegion": REGION.get(st, "region-01"),
        "ServiceConnection": "sc-demo-sovereign" if sov else "sc-demo-global",
        "KeyVaultName": f"kv-demo-{st}",
        "SqlServerName": f"sql-demo-{st}",
        "StorageAccount": f"stdemo{st.replace('-', '')}{rng.randint(100, 999)}",
        "AppInsightsName": f"appi-demo-{st}",
        "MaintenanceWindowUtc": rng.choice(["Sun 02:00", "Sat 23:00", "Wed 03:00"]),
        "DbPassword": "$(DbPassword)",
        "ApiKey": "$(ApiKey)",
    }
    assert list(v) == NAMES
    return v

# One deliberate fault per sample: (stage, variable, new value or None to delete, rule).
FAULTS = {
    "drift":            ("prod-03", "CacheTtlSeconds", None, "V1"),
    "secret-plaintext": ("test", "DbPassword", "plaintext-demo-value", "V2"),
    "scaling":          ("prod-04", "ReplicaCount", "30", "V3"),
    "debug-in-prod":    ("prod-02", "LogLevel", "Debug", "V4"),
    "env-bleed":        ("prod-01", "ApiBaseUrl", "https://api.stage.demo.example", "V5"),
}

def fmt(x):
    if isinstance(x, bool):
        return "true" if x else "false"
    return str(x)

def write(folder, st, v):
    folder.mkdir(parents=True, exist_ok=True)
    lines = [f"# Program 4 demo variables for stage '{st}' (generated: tools/gen_program4_vars.py).",
             "# Values are quoted: Azure DevOps variables are strings, and bare true/on/off are YAML booleans.",
             "variables:"]
    for k, val in v.items():
        lines += [f"- name: {k}", f"  value: '{fmt(val)}'"]
    (folder / f"{st}.yml").write_text("\n".join(lines) + "\n")

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=4)
    ap.add_argument("--out", default="pipelines/program4")
    a = ap.parse_args()
    rng = random.Random(a.seed)
    good = {st: stage_vars(rng, st) for st in STAGES}
    out = pathlib.Path(a.out)
    for sub in ("vars", "samples"):
        shutil.rmtree(out / sub, ignore_errors=True)
    for st, v in good.items():
        write(out / "vars", st, v)
    for name, (st, key, val, _rule) in FAULTS.items():
        bad = copy.deepcopy(good)
        if val is None:
            del bad[st][key]
        else:
            bad[st][key] = val
        for s2, v in bad.items():
            write(out / "samples" / name, s2, v)
    print(f"seed {a.seed}: {len(STAGES)} stages x {len(NAMES)} variables = {len(STAGES) * len(NAMES)}; "
          f"{len(FAULTS)} fault samples")

if __name__ == "__main__":
    main()
