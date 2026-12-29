//! Build provenance for the footer: the build host, the short commit and the
//! build time. `BUILD_HOST` overrides the host, as CI runners have random names.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=BUILD_HOST");
    let host = std::env::var("BUILD_HOST")
        .ok()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| run("hostname", &["-s"]));
    println!("cargo:rustc-env=BUILD_HOST={host}");
    println!("cargo:rustc-env=BUILD_SHA={}", run("git", &["rev-parse", "--short", "HEAD"]));
    println!("cargo:rustc-env=BUILD_TIMESTAMP={}", run("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]));
    for path in ["build.rs", "src", "index.html", ".git/HEAD", ".git/refs/heads"] {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn run(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}
