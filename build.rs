// build.rs
//
// Handles two optional features:
//
//   c-oracle        – links the installed system libespeak-ng for FFI.
//   bundled-espeak  – downloads espeak-ng 1.52.0 source from GitHub,
//                     builds it with CMake, and emits:
//                       ESPEAK_NG_BIN   path to the compiled binary
//                       ESPEAK_NG_DATA  path to the espeak-ng-data directory
//                     so benchmarks can use them without espeak-ng on PATH.
//
// The bundled build is cached in Cargo's OUT_DIR.  Running `cargo clean`
// removes the cache and forces a full rebuild on the next run.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::{env, fs};

#[path = "build/checksum.rs"]
mod checksum;

// ---------------------------------------------------------------------------
// Espeak-ng release to download
// ---------------------------------------------------------------------------

const VERSION: &str = "1.52.0";
const TARBALL_URL: &str = "https://github.com/espeak-ng/espeak-ng/archive/refs/tags/1.52.0.tar.gz";
const TARBALL_SHA256: &str = "bb4338102ff3b49a81423da8a1a158b420124b055b60fa76cfb4b18677130a23";

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() -> Result<(), String> {
    // Always re-run when the build script's own sources change.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/checksum.rs");

    let bundled = env::var("CARGO_FEATURE_BUNDLED_ESPEAK").is_ok();
    let c_oracle = env::var("CARGO_FEATURE_C_ORACLE").is_ok();

    if bundled {
        let install_dir = build_espeak_ng()?;
        emit_bundled_env(&install_dir)?;

        // If c-oracle is also active, link against the bundled library.
        if c_oracle {
            let lib_dir = install_dir.join("lib");
            println!("cargo:rustc-link-search=native={}", lib_dir.display());
            println!("cargo:rustc-link-lib=espeak-ng");
            emit_bundled_link_deps()?;
        }
    } else if c_oracle {
        // No bundled build – link against the system espeak-ng.
        link_system_espeak()?;
    }
    Ok(())
}

fn out_dir() -> Result<PathBuf, String> {
    env::var("OUT_DIR")
        .map(PathBuf::from)
        .map_err(|e| format!("OUT_DIR is not set: {e}"))
}

/// Link extra static dependencies produced by the bundled CMake build.
/// These are needed when only `libespeak-ng.a` is installed.
fn emit_bundled_link_deps() -> Result<(), String> {
    let build_dir = out_dir()?.join(format!("espeak-ng-{VERSION}-build"));

    let ucd_dir = build_dir.join("src").join("ucd-tools");
    println!("cargo:rustc-link-search=native={}", ucd_dir.display());
    println!("cargo:rustc-link-lib=ucd");

    let speech_dir = build_dir.join("src").join("speechPlayer");
    println!("cargo:rustc-link-search=native={}", speech_dir.display());
    println!("cargo:rustc-link-lib=speechPlayer");

    // speechPlayer is C++, so static linking needs the C++ runtime.
    #[cfg(target_os = "linux")]
    println!("cargo:rustc-link-lib=stdc++");
    #[cfg(target_os = "macos")]
    println!("cargo:rustc-link-lib=c++");
    Ok(())
}

// ---------------------------------------------------------------------------
// System espeak-ng linking  (c-oracle without bundled-espeak)
// ---------------------------------------------------------------------------

fn link_system_espeak() -> Result<(), String> {
    let found = Command::new("pkg-config")
        .args(["--libs", "--cflags", "espeak-ng"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !found {
        println!("cargo:rustc-link-lib=espeak-ng");
        return Ok(());
    }
    let out = Command::new("pkg-config")
        .args(["--libs", "espeak-ng"])
        .output()
        .map_err(|e| format!("pkg-config must be on PATH when c-oracle feature is enabled: {e}"))?;
    let libs = String::from_utf8(out.stdout)
        .map_err(|e| format!("pkg-config printed invalid UTF-8: {e}"))?;
    for token in libs.split_whitespace() {
        if let Some(lib) = token.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        } else if let Some(path) = token.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Bundled build
// ---------------------------------------------------------------------------

/// Builds espeak-ng from source and returns the install prefix.
fn build_espeak_ng() -> Result<PathBuf, String> {
    let out_dir = out_dir()?;
    let install_dir = out_dir.join(format!("espeak-ng-{VERSION}-install"));
    let stamp = install_dir.join(".build-complete");

    if checksum::is_verified_build(&stamp, TARBALL_SHA256) {
        // Already built – nothing to do.
        eprintln!(
            "[bundled-espeak] cached build found at {}",
            install_dir.display()
        );
        return Ok(install_dir);
    }

    eprintln!("[bundled-espeak] building espeak-ng {VERSION} – this may take a minute…");

    remove_leftovers(&out_dir)?;
    let src_dir = download_and_extract(&out_dir)?;
    cmake_build(&src_dir, &out_dir, &install_dir)?;

    // Write stamp so subsequent builds skip straight here.
    fs::write(&stamp, TARBALL_SHA256)
        .map_err(|e| format!("[bundled-espeak] cannot write {}: {e}", stamp.display()))?;
    eprintln!(
        "[bundled-espeak] build complete → {}",
        install_dir.display()
    );
    Ok(install_dir)
}

/// Download the tarball (if needed), verify and extract it.  Returns the source dir.
/// Fails when the digest does not match.
fn download_and_extract(out_dir: &Path) -> Result<PathBuf, String> {
    let tarball = out_dir.join(format!("espeak-ng-{VERSION}.tar.gz"));
    let src_dir = out_dir.join(format!("espeak-ng-{VERSION}"));

    if !tarball.exists() {
        eprintln!("[bundled-espeak] downloading {TARBALL_URL}");
        download_file(TARBALL_URL, &tarball)?;
    }

    checksum::verify_sha256(&tarball, TARBALL_SHA256)
        .map_err(|e| format!("[bundled-espeak] {e}"))?;
    eprintln!("[bundled-espeak] extracting tarball…");
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&tarball)
        .arg("-C")
        .arg(out_dir)
        .status()
        .map_err(|e| format!("[bundled-espeak] `tar` must be available: {e}"))?;
    if !status.success() {
        return Err("[bundled-espeak] tar extraction failed".to_owned());
    }

    Ok(src_dir)
}

/// Removes what an earlier, unverified or unfinished build left behind, except the
/// tarball, which is verified again before use.
fn remove_leftovers(out_dir: &Path) -> Result<(), String> {
    for suffix in ["", "-build", "-install"] {
        let dir = out_dir.join(format!("espeak-ng-{VERSION}{suffix}"));
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|e| format!("[bundled-espeak] cannot remove {}: {e}", dir.display()))?;
        }
    }
    Ok(())
}

/// Download `url` to `dest` using curl (falling back to wget).
fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    // Try curl first (available on macOS and most Linux distros).
    let curl_ok = Command::new("curl")
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--output",
        ])
        .arg(dest)
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if curl_ok {
        return Ok(());
    }

    // Fall back to wget.
    eprintln!("[bundled-espeak] curl failed or not found, trying wget…");
    let wget_ok = Command::new("wget")
        .args(["--quiet", "-O"])
        .arg(dest)
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if wget_ok {
        Ok(())
    } else {
        Err(format!(
            "[bundled-espeak] failed to download {url}: neither `curl` nor `wget` succeeded"
        ))
    }
}

/// Configure, build, and install espeak-ng with CMake.
fn cmake_build(src: &Path, out_dir: &Path, install: &Path) -> Result<(), String> {
    let build_dir = out_dir.join(format!("espeak-ng-{VERSION}-build"));
    fs::create_dir_all(&build_dir).map_err(|e| {
        format!(
            "[bundled-espeak] cannot create {}: {e}",
            build_dir.display()
        )
    })?;

    // Detect parallelism.
    let jobs = available_parallelism();

    // --- Configure ---
    eprintln!("[bundled-espeak] cmake configure…");
    let status = Command::new("cmake")
        .arg("-S")
        .arg(src)
        .arg("-B")
        .arg(&build_dir)
        .arg(format!("-DCMAKE_INSTALL_PREFIX={}", install.display()))
        .args([
            "-DCMAKE_BUILD_TYPE=Release",
            // Disable optional audio / speech backends that need extra libs.
            "-DUSE_LIBPCAUDIO=OFF",
            "-DUSE_MBROLA=OFF",
            "-DUSE_LIBSONIC=OFF",
            // Keep Klatt synthesizer (it's pure C, no extra deps).
            "-DUSE_KLATT=ON",
            // Don't build tests (saves build time).
            "-DENABLE_TESTS=OFF",
        ])
        .status();
    check_step(status, "configure")?;

    // --- Build ---
    eprintln!("[bundled-espeak] cmake build (j={jobs})…");
    let status = Command::new("cmake")
        .arg("--build")
        .arg(&build_dir)
        .args(["--parallel", &jobs.to_string()])
        .status();
    check_step(status, "build")?;

    // --- Install ---
    eprintln!("[bundled-espeak] cmake install…");
    let status = Command::new("cmake")
        .arg("--install")
        .arg(&build_dir)
        .status();
    check_step(status, "install")
}

fn check_step(status: std::io::Result<ExitStatus>, step: &str) -> Result<(), String> {
    let status = status.map_err(|e| {
        format!("[bundled-espeak] `cmake` must be installed (https://cmake.org): {e}")
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("[bundled-espeak] cmake {step} failed: {status}"))
    }
}

/// Emit `cargo:rustc-env` variables that the bench binary reads at compile time.
fn emit_bundled_env(install: &Path) -> Result<(), String> {
    // Binary
    let bin = install.join("bin").join("espeak-ng");
    if !bin.exists() {
        return Err(format!(
            "[bundled-espeak] expected binary at {} but it was not found after build",
            bin.display()
        ));
    }
    println!("cargo:rustc-env=ESPEAK_NG_BIN={}", bin.display());

    // Data directory – CMake installs it at one of these locations depending
    // on the platform and cmake version.
    let candidates = [
        install.join("lib").join("espeak-ng-data"),
        install.join("share").join("espeak-ng-data"),
        // Debian multiarch layout
        install
            .join("lib")
            .join("x86_64-linux-gnu")
            .join("espeak-ng-data"),
        install
            .join("lib")
            .join("aarch64-linux-gnu")
            .join("espeak-ng-data"),
    ];
    let data_dir = candidates.iter().find(|p| p.exists()).ok_or_else(|| {
        format!(
            "[bundled-espeak] could not find espeak-ng-data under {}; searched {}",
            install.display(),
            candidates
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;
    println!("cargo:rustc-env=ESPEAK_NG_DATA={}", data_dir.display());

    eprintln!(
        "[bundled-espeak] binary : {}\n\
         [bundled-espeak] data   : {}",
        bin.display(),
        data_dir.display()
    );
    Ok(())
}

/// Number of logical CPUs, capped at 8 to avoid memory pressure on CI.
fn available_parallelism() -> usize {
    // std::thread::available_parallelism is stable since 1.59.
    std::thread::available_parallelism()
        .map(|n| n.get().min(8))
        .unwrap_or(4)
}
