use std::fs;
use std::path::Path;

fn main() {
    let rb = if Path::new("policy/policy.rubyc").exists() {
        fs::read("policy/policy.rubyc").unwrap()
    } else {
        fs::read("policy/policy.rb").unwrap()
    };

    let daemon = if Path::new("daemon/target/x86_64-unknown-linux-musl/release/tskkZXd").exists() {
        fs::read("daemon/target/x86_64-unknown-linux-musl/release/tskkZXd").unwrap()
    } else if Path::new("daemon/target/aarch64-unknown-linux-musl/release/tskkZXd").exists() {
        fs::read("daemon/target/aarch64-unknown-linux-musl/release/tskkZXd").unwrap()
    } else {
        fs::read("daemon/src/main.rs").unwrap()
    };

    let mut out = Vec::from(&b"TSKKMGR\0"[..]);
    out.extend_from_slice(&(rb.len() as u32).to_le_bytes());
    out.extend_from_slice(&(daemon.len() as u32).to_le_bytes());
    out.extend_from_slice(&rb);
    out.extend_from_slice(&daemon);
    fs::write("dist/tskkZX.m", out).expect("failed to write dist/tskkZX.m");
}
