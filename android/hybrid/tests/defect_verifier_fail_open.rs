//! Seeded defect witness for `verifier-fail-open-and-dishonest-receipts-android` (`LLP 1207` D7):
//! builds a real Android hybrid ARM64 release APK via `android/hybrid/build.sh`, runs the shipping
//! `exact-android-tool verify-hybrid` verifier against both honest and deficient APKs (tampered
//! signature bytes, smuggled local-dev `assets/exact-origin.txt`, and missing `--app-dir`), proves
//! the honest APK installs and renders live on an attached Android emulator while the tampered APK
//! is rejected by Android PackageManager, and catches a seeded fail-open verifier that emits a
//! dishonest success receipt for the tampered APK.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const PKG: &str = "org.exact.verifyprobe";
const DUMP_PATH: &str = "/sdcard/exact-verify-probe.xml";

const VERIFY_PROBE_APP: &str = r##"
component App:
  view:
    column width="100%" height="100%" background-color="#f8fafc" padding=24 gap=16:
      text "Verify Probe | ok" font-size=22 testId="verify-status"
"##;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repo root")
}

fn adb(serial: &str, args: &[&str]) -> (bool, String, String) {
    let out = Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(args)
        .output()
        .expect("invoke adb");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn pick_available_device() -> String {
    if let Ok(serial) = std::env::var("EXACT_ANDROID_SERIAL") {
        let trimmed = serial.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    let out = Command::new("adb")
        .arg("devices")
        .output()
        .expect("run adb devices");
    assert!(
        out.status.success(),
        "adb devices failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut online: Vec<String> = Vec::new();
    for line in stdout.lines().skip(1) {
        let mut parts = line.split_whitespace();
        if let (Some(serial), Some("device")) = (parts.next(), parts.next()) {
            online.push(serial.to_owned());
        }
    }
    if online.is_empty() {
        eprintln!(
            "Android emulator unavailable (exit 77): no online device in `adb devices`:\n{stdout}"
        );
        std::process::exit(77);
    }
    for serial in &online {
        let (ok, dump, _) = adb(serial, &["shell", "dumpsys", "accessibility"]);
        if ok && !dump.contains("Ui Automation[") {
            return serial.clone();
        }
    }
    eprintln!(
        "Android emulator unavailable (exit 77): every online device ({online:?}) holds a foreign UiAutomation connection"
    );
    std::process::exit(77);
}

struct TempStage(PathBuf);

impl TempStage {
    fn new(prefix: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp stage dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempStage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct InstalledApk {
    serial: String,
    pkg: String,
}

impl Drop for InstalledApk {
    fn drop(&mut self) {
        let _ = adb(&self.serial, &["shell", "am", "force-stop", &self.pkg]);
        let _ = adb(&self.serial, &["shell", "rm", "-f", DUMP_PATH]);
        let _ = adb(&self.serial, &["uninstall", &self.pkg]);
    }
}

fn resolve_android_sdk() -> PathBuf {
    if let Some(sdk) =
        std::env::var_os("ANDROID_HOME").or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
    {
        return PathBuf::from(sdk)
            .canonicalize()
            .expect("canonical ANDROID_HOME");
    }
    let home = std::env::var_os("HOME").expect("HOME set");
    let default = if cfg!(target_os = "macos") {
        PathBuf::from(home).join("Library/Android/sdk")
    } else {
        PathBuf::from(home).join("Android/Sdk")
    };
    default
        .canonicalize()
        .expect("canonical default Android SDK")
}

fn latest_build_tools(sdk: &Path) -> PathBuf {
    let mut dirs: Vec<(Vec<u32>, String, PathBuf)> = fs::read_dir(sdk.join("build-tools"))
        .expect("read build-tools")
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let name = e.file_name().to_str()?.to_owned();
            let parts = name
                .split('.')
                .map(|seg| seg.parse::<u32>().ok())
                .collect::<Option<Vec<u32>>>()?;
            Some((parts, name, p))
        })
        .collect();
    dirs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    dirs.pop().expect("at least one build-tools version").2
}

fn build_honest_apk(root: &Path, stage: &Path) -> (PathBuf, PathBuf) {
    let app_dir = stage.join("verify-probe-app");
    fs::create_dir_all(&app_dir).unwrap();
    fs::write(app_dir.join("app.contract"), VERIFY_PROBE_APP).unwrap();
    fs::write(
        app_dir.join("app.json"),
        format!(r#"{{"name":"VerifyProbe","app":{{"name":"VerifyProbe","id":"{PKG}"}}}}"#),
    )
    .unwrap();
    let apk_path = stage.join("verify-probe.apk");
    let status = Command::new(root.join("android/hybrid/build.sh"))
        .arg(&app_dir)
        .args(["--out"])
        .arg(&apk_path)
        .args([
            "--pkg",
            PKG,
            "--name",
            "VerifyProbe",
            "--profile",
            "release",
        ])
        .current_dir(root)
        .status()
        .expect("run android/hybrid/build.sh");
    assert!(status.success(), "android/hybrid/build.sh failed: {status}");
    (app_dir, apk_path)
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

fn u16_le(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

fn u32_le(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// Flip one byte inside `assets/app.plan` and recompute its ZIP CRC-32 in both local and central
/// headers while preserving ZIP offsets, 16 KiB alignment, and `APK Sig Block 42` framing so only
/// cryptographic v2/v3 signature verification catches the tampering.
fn write_tampered_plan_apk(honest_apk: &Path, out_apk: &Path) {
    let mut bytes = fs::read(honest_apk).expect("read honest APK");
    let eocd = bytes.len().checked_sub(22).expect("APK >= 22 bytes");
    assert_eq!(&bytes[eocd..eocd + 8], b"PK\x05\x06\0\0\0\0", "valid EOCD");
    let count = u16_le(&bytes, eocd + 10) as usize;
    let cd_offset = u32_le(&bytes, eocd + 16) as usize;

    let mut cursor = cd_offset;
    let mut patched = false;
    for _ in 0..count {
        assert_eq!(&bytes[cursor..cursor + 4], b"PK\x01\x02", "central header");
        let method = u16_le(&bytes, cursor + 10);
        let comp_len = u32_le(&bytes, cursor + 20) as usize;
        let name_len = u16_le(&bytes, cursor + 28) as usize;
        let extra_len = u16_le(&bytes, cursor + 30) as usize;
        let comment_len = u16_le(&bytes, cursor + 32) as usize;
        let local_offset = u32_le(&bytes, cursor + 42) as usize;
        let name = &bytes[cursor + 46..cursor + 46 + name_len];
        if name == b"assets/app.plan" {
            assert_eq!(method, 0, "assets/app.plan must be stored uncompressed");
            assert!(comp_len > 0, "assets/app.plan must be non-empty");
            assert_eq!(
                &bytes[local_offset..local_offset + 4],
                b"PK\x03\x04",
                "local header"
            );
            let local_name_len = u16_le(&bytes, local_offset + 26) as usize;
            let local_extra_len = u16_le(&bytes, local_offset + 28) as usize;
            let data_start = local_offset + 30 + local_name_len + local_extra_len;
            let data_end = data_start + comp_len;
            bytes[data_end - 1] ^= 0x01;
            let new_crc = crc32_ieee(&bytes[data_start..data_end]).to_le_bytes();
            bytes[local_offset + 14..local_offset + 18].copy_from_slice(&new_crc);
            bytes[cursor + 16..cursor + 20].copy_from_slice(&new_crc);
            patched = true;
            break;
        }
        cursor += 46 + name_len + extra_len + comment_len;
    }
    assert!(patched, "assets/app.plan entry not found in honest APK");
    fs::write(out_apk, &bytes).expect("write tampered APK");
}

/// Produce a genuinely v3-signed, 16 KiB-aligned APK carrying the local-dev origin rewrite
/// `assets/exact-origin.txt`, which release verification must refuse without `--allow-cleartext`.
fn write_origin_leak_apk(root: &Path, sdk: &Path, stage: &Path, honest_apk: &Path) -> PathBuf {
    let bt = latest_build_tools(sdk);
    let repack = stage.join("origin-repack");
    fs::create_dir_all(repack.join("assets")).unwrap();
    let unsigned = repack.join("unsigned.apk");
    let aligned = repack.join("aligned.apk");
    let signed = stage.join("origin-leak.apk");
    fs::copy(honest_apk, &unsigned).expect("copy honest APK for origin repack");
    fs::write(
        repack.join("assets/exact-origin.txt"),
        "https://probe.invalid\nhttp://127.0.0.1:18080\n",
    )
    .expect("write assets/exact-origin.txt");

    let zip_ok = Command::new("zip")
        .current_dir(&repack)
        .args(["-q", "-0", "-u", "unsigned.apk", "assets/exact-origin.txt"])
        .status()
        .expect("run zip")
        .success();
    assert!(zip_ok, "zip failed adding assets/exact-origin.txt");

    let align_ok = Command::new(bt.join("zipalign"))
        .args(["-f", "-P", "16", "4"])
        .arg(&unsigned)
        .arg(&aligned)
        .status()
        .expect("run zipalign")
        .success();
    assert!(align_ok, "zipalign failed for origin-leak APK");

    let keystore = root.join("target/android/debug.keystore");
    let sign_ok = Command::new(bt.join("apksigner"))
        .args(["sign", "--v1-signing-enabled", "false", "--ks"])
        .arg(&keystore)
        .args([
            "--ks-pass",
            "pass:android",
            "--ks-key-alias",
            "exact",
            "--key-pass",
            "pass:android",
            "--out",
        ])
        .arg(&signed)
        .arg(&aligned)
        .status()
        .expect("run apksigner")
        .success();
    assert!(sign_ok, "apksigner failed for origin-leak APK");
    signed
}

/// Construct an out-of-band shadow Android SDK whose `apksigner` fails open (prints a v3
/// verification line and exits 0 without validating the APK's cryptographic digest).
fn create_fail_open_sdk(real_sdk: &Path, stage: &Path) -> PathBuf {
    let shadow = stage.join("shadow-sdk");
    fs::create_dir_all(shadow.join("build-tools")).unwrap();
    symlink(real_sdk.join("platforms"), shadow.join("platforms")).expect("symlink platforms");
    symlink(real_sdk.join("ndk"), shadow.join("ndk")).expect("symlink ndk");

    for entry in fs::read_dir(real_sdk.join("build-tools")).expect("read real build-tools") {
        let entry = entry.expect("build-tools entry");
        let src_ver = entry.path();
        if !src_ver.is_dir() {
            continue;
        }
        let dst_ver = shadow.join("build-tools").join(entry.file_name());
        fs::create_dir_all(&dst_ver).unwrap();
        for tool in fs::read_dir(&src_ver).expect("read build-tools version dir") {
            let tool = tool.expect("tool entry");
            let name = tool.file_name();
            if name == "apksigner" {
                let fake = dst_ver.join("apksigner");
                fs::write(
                    &fake,
                    "#!/bin/sh\necho \"Verifies\"\necho \"Verified using v3 scheme (APK Signature Scheme v3): true\"\nexit 0\n",
                )
                .expect("write fail-open apksigner shim");
                fs::set_permissions(&fake, fs::Permissions::from_mode(0o755))
                    .expect("chmod fail-open apksigner shim");
            } else {
                symlink(tool.path(), dst_ver.join(&name)).expect("symlink build-tools item");
            }
        }
    }
    shadow
}

fn run_verify_hybrid(
    tool_bin: &Path,
    apk: &Path,
    app_dir: &Path,
    sdk_override: Option<&Path>,
) -> (bool, String, String) {
    let mut cmd = Command::new(tool_bin);
    cmd.args(["verify-hybrid"])
        .arg(apk)
        .args(["--app-dir"])
        .arg(app_dir)
        .args(["--package", PKG]);
    if let Some(sdk) = sdk_override {
        cmd.env("ANDROID_HOME", sdk).env("ANDROID_SDK_ROOT", sdk);
    }
    let out = cmd
        .output()
        .expect("invoke exact-android-tool verify-hybrid");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn verify_live_launch_on_emulator(serial: &str, apk: &Path) {
    let _guard = InstalledApk {
        serial: serial.to_owned(),
        pkg: PKG.to_owned(),
    };
    let _ = adb(serial, &["shell", "am", "force-stop", PKG]);
    let _ = adb(serial, &["uninstall", PKG]);
    let (ok, out, err) = adb(serial, &["install", "-r", apk.to_str().unwrap()]);
    assert!(
        ok,
        "honest APK install failed on {serial}: stdout={out:?} stderr={err:?}"
    );
    let (ok, out, err) = adb(
        serial,
        &[
            "shell",
            "am",
            "start",
            "-W",
            "-n",
            &format!("{PKG}/exact.android.ExactActivity"),
        ],
    );
    assert!(
        ok,
        "honest APK launch failed on {serial}: stdout={out:?} stderr={err:?}"
    );

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut last_xml = String::new();
    while Instant::now() < deadline {
        let (dump_ok, _, _) = adb(serial, &["shell", "uiautomator", "dump", DUMP_PATH]);
        if dump_ok {
            let (cat_ok, xml, _) = adb(serial, &["shell", "cat", DUMP_PATH]);
            if cat_ok && xml.contains("Verify Probe | ok") {
                return;
            }
            last_xml = xml;
        }
        thread::sleep(Duration::from_millis(250));
    }
    panic!("timed out waiting for Verify Probe | ok on {serial}; last xml={last_xml:?}");
}

#[test]
#[ignore = "requires an attached Android emulator and Android SDK"]
fn android_verifier_refuses_deficient_apks_and_catches_fail_open_seed() {
    let serial = pick_available_device();
    let root = repo_root();
    let real_sdk = resolve_android_sdk();
    let stage = TempStage::new("exact-android-verifier-defect");

    // 1. Build a real signed ARM64 release APK (which also builds `exact-android-tool`).
    let (app_dir, honest_apk) = build_honest_apk(&root, stage.path());
    let tool_bin = root.join("target/host-dev/exact-android-tool");
    assert!(
        tool_bin.is_file(),
        "expected built exact-android-tool at {}",
        tool_bin.display()
    );

    // 2. Honest release APK passes `verify-hybrid` with a complete receipt AND renders on Android.
    let (ok, stdout, stderr) = run_verify_hybrid(&tool_bin, &honest_apk, &app_dir, None);
    assert!(
        ok && stdout.contains("HybridSizes {") && stdout.contains("android_library:"),
        "honest APK verification failed: ok={ok} stdout={stdout:?} stderr={stderr:?}"
    );
    verify_live_launch_on_emulator(&serial, &honest_apk);

    // 3. Missing `--app-dir` fails closed (never silently defaults to plain org.exact.app).
    let missing_dir = stage.path().join("missing-app-dir");
    let (ok, stdout, stderr) = run_verify_hybrid(&tool_bin, &honest_apk, &missing_dir, None);
    assert!(
        !ok && stderr.contains("does not exist or is not a directory"),
        "missing --app-dir must fail closed: ok={ok} stdout={stdout:?} stderr={stderr:?}"
    );

    // 4. Signed APK carrying local-dev `assets/exact-origin.txt` fails closed in release verify.
    let origin_leak_apk = write_origin_leak_apk(&root, &real_sdk, stage.path(), &honest_apk);
    let (ok, stdout, stderr) = run_verify_hybrid(&tool_bin, &origin_leak_apk, &app_dir, None);
    assert!(
        !ok && stderr.contains("assets/exact-origin.txt"),
        "origin-leak APK must fail closed without --allow-cleartext: ok={ok} stdout={stdout:?} stderr={stderr:?}"
    );

    // 5. Tampered APK (1 byte flipped in assets/app.plan, ZIP CRC-32 updated, Sig Block intact)
    //    is refused by both unseeded `verify-hybrid` and Android PackageManager.
    let tampered_apk = stage.path().join("tampered-plan.apk");
    write_tampered_plan_apk(&honest_apk, &tampered_apk);
    let (ok, stdout, stderr) = run_verify_hybrid(&tool_bin, &tampered_apk, &app_dir, None);
    assert!(
        !ok && stderr.contains("verify APK signature failed"),
        "unseeded verifier must refuse tampered APK: ok={ok} stdout={stdout:?} stderr={stderr:?}"
    );

    // 6. Seeded fail-open verifier: shadow SDK with fail-open `apksigner` causes the verifier to
    //    emit a dishonest exit-0 `HybridSizes` receipt for the tampered APK; cross-checking against
    //    real `adb install` on the Android emulator exposes and refuses the dishonest receipt.
    let shadow_sdk = create_fail_open_sdk(&real_sdk, stage.path());
    let (seeded_ok, seeded_out, seeded_err) =
        run_verify_hybrid(&tool_bin, &tampered_apk, &app_dir, Some(&shadow_sdk));
    assert!(
        seeded_ok && seeded_out.contains("HybridSizes {"),
        "seeded fail-open verifier must produce a dishonest success receipt to test refusal: ok={seeded_ok} out={seeded_out:?} err={seeded_err:?}"
    );

    let (install_ok, install_out, install_err) =
        adb(&serial, &["install", "-r", tampered_apk.to_str().unwrap()]);
    assert!(
        !install_ok,
        "Android PackageManager unexpectedly installed tampered APK: stdout={install_out:?} stderr={install_err:?}"
    );
    let combined = format!("{install_out} {install_err}");
    assert!(
        combined.contains("INSTALL_PARSE_FAILED_NO_CERTIFICATES")
            || combined.contains("Failed to verify")
            || combined.contains("digest")
            || combined.contains("INSTALL_FAILED"),
        "unexpected adb install failure for tampered APK: {combined:?}"
    );

    eprintln!(
        "seed refused: android-verifier-fail-open :: fail-open verifier emitted success receipt for tampered APK rejected by Android PackageManager"
    );
}
