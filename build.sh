#!/usr/bin/env bash
set -euo pipefail
unset CARGO_TARGET_DIR
cd "$(dirname "$0")"
mkdir -p dist

# 1. Compile Ruby policy via rubyc
rubyc policy/policy.rb -o policy/policy.rubyc
rubyc policy/policy.rb --emit-asm -o policy/policy_kernel.s
sed -i 's/\.globl main/.globl rubyc_main/; s/^main:/rubyc_main:/; s/@PLT//g; s/\.intel_syntax noprefix//g; s/\.section \.note\.GNU-stack.*//g' policy/policy_kernel.s

# 2. Build BIOS Multiboot2 kernel (tskkZX.k)
(cd bios && cargo +nightly build --release --offline)
cp bios/target/x86_64-unknown-none/release/tskkZX dist/tskkZX.k

# 3. Build UEFI universal chainloader (tskkZX.efi)
(cd uefi && cargo build --release --offline)
cp uefi/target/x86_64-unknown-uefi/release/tskkZX-uefi.efi dist/tskkZX.efi

# 4. Build C LD_PRELOAD payload (libtskkzx.so), eBPF payload, COBOL policy & Kotlin companion
gcc -O3 -shared -fPIC native/libtskkzx_hook.c -ldl -o dist/libtskkzx.so
if command -v clang >/dev/null 2>&1; then
    clang -O2 -g -target bpf -I"/usr/include/$(uname -m)-linux-gnu" -c ebpf/tskkzx_bpf.c -o dist/tskkzx_bpf.o
fi
if command -v cobc >/dev/null 2>&1; then
    cobc -x -O2 cobol/zeta_policy.cob -o dist/zeta_policy
fi
if command -v kotlinc >/dev/null 2>&1; then
    kotlinc kotlin/ZetaWatcher.kt -include-runtime -d dist/ZetaWatcher.jar
fi

# 5. Build static Linux daemon (Rust + C zeta_tune.c) and pack into tskkZX.m
(cd daemon && cargo build --release --target x86_64-unknown-linux-musl --offline)
rustc daemon/pack.rs -o /tmp/tskkzx_pack && /tmp/tskkzx_pack && rm /tmp/tskkzx_pack

ls -lh dist/
