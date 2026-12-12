# Sourced by the Windows Android build (build-rust-win.sh): the NDK's clang as the linker and C
# compiler for Rust's Android targets (ring and the like compile C), and a JDK 17+ for Gradle.
# env.sh beside this file is the macOS path (zsh, keychain, $HOME/Library); this one exists
# because the fork is built on Windows too. Same versions: NDK 27.1.12297006, API 29.
if [ -n "${LOCALAPPDATA:-}" ]; then local_sdk=$(cygpath -u "$LOCALAPPDATA")/Android/Sdk; fi
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-${local_sdk:-$HOME/Android/Sdk}}}
NDK=${ANDROID_NDK_HOME:-$SDK/ndk/27.1.12297006}
API=${QUIET_ANDROID_API:-29}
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
  # The linker is the NDK's per-target wrapper (.cmd: Rust's Command runs batch files itself, and
  # the wrapper supplies --target). cc-rs is given plain clang.exe, which resolves without the
  # wrapper-name guessing that has bitten this NDK here; cc-rs adds --target for an Android target.
  linker=$nbin/$t$API-clang
  if [ -f "$bin/$t$API-clang.cmd" ]; then linker=$linker.cmd; else linker=$linker$exe; fi
  export CARGO_TARGET_${T}_LINKER=$linker
  export CC_${t//-/_}=$nbin/clang$exe CXX_${t//-/_}=$nbin/clang++$exe
  export AR_${t//-/_}=$nbin/llvm-ar$exe RANLIB_${t//-/_}=$nbin/llvm-ranlib$exe
done
export READELF=$nbin/llvm-readelf$exe STRIP_ANDROID=$nbin/llvm-strip$exe
# Where the cross build's artifacts go: the repo's own target/ (absolute, since the build script
# has already cd'd to the repo root and a later `cd` must not move it), or QUIET_ANDROID_TARGET_DIR.
# An inherited CARGO_TARGET_DIR is deliberately ignored: on this machine it points at the desktop
# build, and letting it through once sent a whole Android build into the wrong directory.
export CARGO_TARGET_DIR=${QUIET_ANDROID_TARGET_DIR:-$(cygpath -m "$PWD")/target}
# sccache on this machine cannot launch the NDK's C compiler (`sccache: cannot find binary path`),
# which kills ring's build script; the cross build goes without it.
unset RUSTC_WRAPPER
# Gradle wants a JDK 17-21 and this machine's ambient JAVA_HOME is a 25, so the JDK is chosen here
# rather than inherited: Android Studio's bundled 21, else 17. QUIET_JAVA_HOME overrides.
for j in "${QUIET_JAVA_HOME:-}" "/c/Program Files/Android/Android Studio/jbr" /c/Program\ Files/Microsoft/jdk-21* /c/Program\ Files/Microsoft/jdk-17*; do
  # an `if`, not `&&`: a false test at the end of a list would trip set -e in the caller
  if [ -n "$j" ] && [ -x "$j/bin/java.exe" ]; then export JAVA_HOME=$(cygpath -m "$j"); break; fi
done
