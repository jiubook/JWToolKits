use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use audio_speed_lib::audio::{Converter, Progress};

/// 冒烟测试：用 ffmpeg 生成 2 秒正弦波，2 倍速后时长应约 1 秒。
/// 本机没有 ffmpeg 时直接跳过，不制造假失败。
#[test]
fn converts_tone_at_double_speed() {
    let converter = Converter::new();
    let status = converter.status();
    if !status.ok {
        eprintln!("跳过：本机未找到 ffmpeg/ffprobe");
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("audio-speed-smoke-{stamp}"));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("tone.wav");

    let generated = Command::new(&status.path)
        .args([
            "-hide_banner",
            "-nostdin",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&input)
        .status()
        .unwrap();
    assert!(generated.success(), "生成测试音频失败");

    let progress: Arc<dyn Fn(Progress) + Send + Sync> = Arc::new(|_| {});
    let result = converter.convert(&input, 2.0, false, progress).unwrap();
    let output = PathBuf::from(&result.output);
    assert!(output.exists(), "输出文件不存在：{}", result.output);

    let info = converter.probe(&output).unwrap();
    assert!(
        (info.duration - 1.0).abs() < 0.1,
        "2 倍速后时长应约 1 秒，实际 {}",
        info.duration
    );

    fs::remove_dir_all(&dir).ok();
}
