# Sourced by the Windows Android build (build-rust-win.sh): the NDK's clang as the linker and C
# compiler for Rust's Android targets (ring and the like compile C), and a JDK 17+ for Gradle.
# env.sh beside this file is the macOS equivalent. Same versions: NDK 27.1.12297006, API 29.
if [ -n "${LOCALAPPDATA:-}" ]; then local_sdk=$(cygpath -u "$LOCALAPPDATA")/Android/Sdk; fi
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-${local_sdk:-$HOME/Android/Sdk}}}
NDK=${ANDROID_NDK_HOME:-$SDK/ndk/27.1.12297006}
API=${ATONACHT_ANDROID_API:-29}
host=windows-x86_64
[ -d "$NDK/toolchains/llvm/prebuilt/$host" ] || host=$(ls "$NDK/toolchains/llvm/prebuilt" | head -1)
bin=$NDK/toolchains/llvm/prebuilt/$host/bin
exe=; [ -f "$bin/llvm-ar.exe" ] && exe=.exe
# Gradle and cargo want native paths in the environment; the shell wants MSYS ones.
export ANDROID_HOME=$(cygpath -m "$SDK") ANDROID_NDK_HOME=$(cygpath -m "$NDK")
# Every path exported for cargo/cc-rs is a native one (C:/...): they are spawned by Windows
# processes, and an MSYS /c/... path answers `os error 3, cannot find path`.
nbin=$(cygpath -m "$bin")
for t in aarch64-linux-android x86_64-linux-android; do
  T=$(echo "$t" | tr 'a-z-' 'A-Z_')
  # The linker is plain clang.exe with --target passed explicitly every time. The NDK's
  # per-target .cmd wrapper works interactively but fails at the final fat-LTO link with
  # 0xc0000142 (DLL init) when Rust spawns it — the .exe plus an explicit --target does not.
  # cc-rs uses plain clang.exe and adds --target itself (the same flags, no wrapper).
  linker=$nbin/clang$exe
  export CARGO_TARGET_${T}_LINKER=$linker
  # (RUSTFLAGS is set after the loop, for the ABI under build — see below.)
  export CC_${t//-/_}=$nbin/clang$exe CXX_${t//-/_}=$nbin/clang++$exe
  export AR_${t//-/_}=$nbin/llvm-ar$exe RANLIB_${t//-/_}=$nbin/llvm-ranlib$exe
done
# Per-target RUSTFLAGS_<target> in the shell env is IGNORED by cargo (it only honors it from
# .cargo/config): the linker then runs without --target=<api> and lld rejects every Android
# arg. Generic RUSTFLAGS applies to whichever target this shell builds, so set it for the
# ABI under build ($ABIS, as build-rust-win.sh reads it; default arm64-v8a). A multi-ABI
# build must therefore run one invocation per ABI — build-rust-win.sh callers do.
case " ${ABIS:-arm64-v8a} " in
  *" x86_64 "*|*" x86_64"*) ab_target=x86_64-linux-android ;;
  *) ab_target=aarch64-linux-android ;;
esac
# arm64/x86_64 linker gets --target=<triple><API> via -Clink-arg only: a bare --target in
# RUSTFLAGS collides with cargo's own --target ("Option 'target' given more than once").
export RUSTFLAGS="-Clink-arg=--target=$ab_target$API"
export READELF=$nbin/llvm-readelf$exe STRIP_ANDROID=$nbin/llvm-strip$exe
# Cross-build artifacts go to the repo's target/ (absolute, since build-rust-win.sh has
# cd'd to the repo root), or ATONACHT_ANDROID_TARGET_DIR. An inherited CARGO_TARGET_DIR is
# ignored so the desktop build's directory is never reused here.
export CARGO_TARGET_DIR=${ATONACHT_ANDROID_TARGET_DIR:-$(cygpath -m "$PWD")/target}
# Unset sccache: it cannot launch the NDK clang on Windows, which breaks ring's build script.
unset RUSTC_WRAPPER
# Gradle wants JDK 17-21; choose one here instead of inheriting JAVA_HOME (Android Studio's
# bundled 21, else 17). ATONACHT_JAVA_HOME overrides.
for j in "${ATONACHT_JAVA_HOME:-}" "/c/Program Files/Android/Android Studio/jbr" /c/Program\ Files/Microsoft/jdk-21* /c/Program\ Files/Microsoft/jdk-17*; do
  # an `if`, not `&&`: a false test at the end of a list would trip set -e in the caller
  if [ -n "$j" ] && [ -x "$j/bin/java.exe" ]; then export JAVA_HOME=$(cygpath -m "$j"); break; fi
done
