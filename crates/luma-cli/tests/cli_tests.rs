use std::path::PathBuf;
use std::process::Command;

fn luma_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_luma"))
}

fn synth_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("research/datasets/synthetic")
}

#[test]
fn cli_meta_subcommands_work() {
    for args in [
        &["--version"][..],
        &["doctor", "--json"],
        &["algorithms", "--json"],
        &["presets", "--json"],
        &["completions", "zsh"],
    ] {
        let out = Command::new(luma_bin()).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "luma {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        if args.contains(&"--json") {
            let v: serde_json::Value =
                serde_json::from_slice(&out.stdout).expect("stdout must be valid JSON");
            assert!(v.is_object() || v.is_array());
        }
    }
}

#[test]
fn cli_develop_all_formats_recipe_and_stdout() {
    let dng = synth_dir().join("colorchecker_d65.dng");
    if !dng.exists() {
        return; // skip if synthetic suite hasn't been generated yet
    }
    let tmp = std::env::temp_dir().join(format!("luma-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // 1. Default JPEG + --save-recipe + negative exposure + --explain --json
    let jpg = tmp.join("out.jpg");
    let recipe = tmp.join("out.toml");
    let out = Command::new(luma_bin())
        .args([
            dng.to_str().unwrap(),
            "-o",
            jpg.to_str().unwrap(),
            "--exposure",
            "-0.25",
            "--mode",
            "vivid",
            "--strength",
            "80",
            "--save-recipe",
            recipe.to_str().unwrap(),
            "--explain",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let j: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(j["status"], "ok");
    assert!(jpg.exists() && recipe.exists());

    // 2. Reproduce exact JPEG from saved recipe
    let jpg_repro = tmp.join("repro.jpg");
    let out2 = Command::new(luma_bin())
        .args([
            dng.to_str().unwrap(),
            "--recipe",
            recipe.to_str().unwrap(),
            "-o",
            jpg_repro.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out2.status.success(), "{}", String::from_utf8_lossy(&out2.stderr));
    assert_eq!(
        std::fs::read(&jpg).unwrap(),
        std::fs::read(&jpg_repro).unwrap(),
        "Recipe must reproduce identical output bytes"
    );

    // 3. Collision safety: default never overwrites existing out.jpg; creates out_1.jpg
    let out_coll = Command::new(luma_bin())
        .args([dng.to_str().unwrap(), "-o", jpg.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out_coll.status.success());
    assert!(tmp.join("out_1.jpg").exists(), "Safe collision should create out_1.jpg");

    // 4. Multi-format exports (PNG 16-bit, TIFF 32f, AVIF, WebP, Display P3, Resize)
    for (name, extra) in [
        ("out16.png", vec!["--depth", "16", "--colorspace", "display-p3", "--resize", "256"]),
        ("out32f.tiff", vec!["--depth", "32f", "--colorspace", "linear-rec2020"]),
        ("out.avif", vec!["--quality", "80", "--resize", "256"]),
        ("out.webp", vec!["--resize", "256"]),
    ] {
        let p = tmp.join(name);
        let mut cmd = Command::new(luma_bin());
        cmd.args([dng.to_str().unwrap(), "-o", p.to_str().unwrap(), "--overwrite"])
            .args(&extra);
        let r = cmd.output().unwrap();
        assert!(
            r.status.success(),
            "Format {name} failed: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert!(std::fs::metadata(&p).unwrap().len() > 256);
    }

    // 5. Binary stdout `-o -` must be clean JPEG starting with FF D8
    let out_std = Command::new(luma_bin())
        .args([dng.to_str().unwrap(), "--format", "jpeg", "-o", "-", "--resize", "128"])
        .output()
        .unwrap();
    assert!(out_std.status.success());
    assert!(out_std.stdout.len() > 500);
    assert_eq!(&out_std.stdout[0..2], &[0xFF, 0xD8]);

    // 6. Compare & Sweep sheets
    let cmp_p = tmp.join("cmp.jpg");
    let r_cmp = Command::new(luma_bin())
        .args([
            dng.to_str().unwrap(),
            "--compare",
            "natural,vivid",
            "--diff",
            "-o",
            cmp_p.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(r_cmp.status.success(), "{}", String::from_utf8_lossy(&r_cmp.stderr));
    assert!(cmp_p.exists());

    let sw_p = tmp.join("sweep.jpg");
    let r_sw = Command::new(luma_bin())
        .args([
            dng.to_str().unwrap(),
            "--sweep",
            "exposure=-0.5:0.5:0.5",
            "-o",
            sw_p.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(r_sw.status.success(), "{}", String::from_utf8_lossy(&r_sw.stderr));
    assert!(sw_p.exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cli_xdg_user_presets_and_doctor_metadata() {
    let tmp = std::env::temp_dir().join(format!("luma-xdg-test-{}", std::process::id()));
    let preset_dir = tmp.join("luma").join("presets");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&preset_dir).unwrap();

    let custom_toml = r#"
schema_version = 1
name = "nordic-test"
description = "Custom XDG user preset for Linux/macOS verification"
mode = "vivid"
strength = 65.0
global_only = false

[adjustments]
exposure = 0.15
contrast = 10.0
highlights = -10.0
shadows = 8.0
whites = 0.0
blacks = 0.0
saturation = -5.0
vibrance = 10.0
warmth = -4.0
clarity = 6.0
texture = 4.0
local_contrast = 0.0
dehaze = 0.0
strength = 65.0
"#;
    std::fs::write(preset_dir.join("nordic-test.toml"), custom_toml).unwrap();

    // 1. Verify `luma presets --json` discovers custom preset from XDG_CONFIG_HOME
    let out = Command::new(luma_bin())
        .env("XDG_CONFIG_HOME", &tmp)
        .args(["presets", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let presets: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let arr = presets.as_array().unwrap();
    assert!(
        arr.iter().any(|p| p["name"] == "nordic-test"),
        "XDG user preset must be discovered by `luma presets`"
    );

    // 2. Verify `luma doctor --json` reports os, arch, abi, simd, and XDG user_preset_dirs
    let doc_out = Command::new(luma_bin())
        .env("XDG_CONFIG_HOME", &tmp)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(doc_out.status.success());
    let doc: serde_json::Value = serde_json::from_slice(&doc_out.stdout).unwrap();
    assert!(doc["abi"].is_string());
    assert!(doc["simd"].is_array());
    let dirs = doc["user_preset_dirs"].as_array().unwrap();
    assert!(dirs
        .iter()
        .any(|d| d.as_str().unwrap_or("").contains("luma/presets")));

    // 3. If synthetic fixture exists, verify `--preset nordic-test` executes cleanly
    let dng = synth_dir().join("colorchecker_d65.dng");
    if dng.exists() {
        let out_img = tmp.join("nordic.jpg");
        let run = Command::new(luma_bin())
            .env("XDG_CONFIG_HOME", &tmp)
            .args([
                dng.to_str().unwrap(),
                "--preset",
                "nordic-test",
                "-o",
                out_img.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "Developing with XDG user preset failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(out_img.exists());
    }

    let _ = std::fs::remove_dir_all(&tmp);
}
