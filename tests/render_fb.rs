//! R08 (protolith fbdev) tests of `--render-fb`. The first test pins H05-AC-20's
//! part "`--render-fb` failure exits 1" with the `stele: no framebuffer
//! (/dev/fb0):` stderr line; it passes on today's binary and must keep passing.

use std::process::Command;

#[test]
fn r08_h05_ac20_render_fb_failure_exits_1_with_no_framebuffer_line() {
    let dir = std::env::temp_dir().join(format!("R08-render-fb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    let missing = dir.join("no-such-page.html");

    let out = Command::new(env!("CARGO_BIN_EXE_stele"))
        .arg("--headless")
        .arg("--render-fb")
        .arg(&missing)
        .env("STELE_FB_SYSFS", dir.join("absent-sysfs"))
        .env("STELE_FB_DEVICE", dir.join("absent-device"))
        .output()
        .expect("run stele");
    let _ = std::fs::remove_dir_all(&dir);

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "H05-AC-20: exit status; stderr: {stderr}");
    assert!(
        stderr.lines().any(|l| l.starts_with("stele: no framebuffer (/dev/fb0):")),
        "H05-AC-20: no-framebuffer stderr line; stderr: {stderr}"
    );
}
