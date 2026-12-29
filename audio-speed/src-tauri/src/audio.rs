use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MIN_SPEED: f64 = 0.1;
const MAX_SPEED: f64 = 10.0;

#[derive(Serialize, Clone, Debug)]
pub struct FfmpegStatus {
    pub ok: bool,
    pub path: String,
    pub ffprobe: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct TrackInfo {
    pub path: String,
    pub name: String,
    pub duration: f64,
    pub sample_rate: u32,
    pub ext: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Progress {
    pub percent: f64,
    pub seconds: f64,
    pub total: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ConvertResult {
    pub output: String,
    pub duration: f64,
}

#[derive(Deserialize)]
struct ProbeOutput {
    format: Option<ProbeFormat>,
    streams: Option<Vec<ProbeStream>>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
}

#[derive(Deserialize)]
struct ProbeStream {
    codec_type: Option<String>,
    sample_rate: Option<String>,
}

/// 持有 ffmpeg 工具链路径与当前子进程，供 Tauri 命令共享。
#[derive(Clone)]
pub struct Converter {
    ffmpeg: Option<PathBuf>,
    ffprobe: Option<PathBuf>,
    child: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
}

impl Converter {
    pub fn new() -> Self {
        Self {
            ffmpeg: find_tool("ffmpeg"),
            ffprobe: find_tool("ffprobe"),
            child: Arc::new(Mutex::new(None)),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn status(&self) -> FfmpegStatus {
        FfmpegStatus {
            ok: self.ffmpeg.is_some() && self.ffprobe.is_some(),
            path: self.ffmpeg.as_deref().map(path_text).unwrap_or_default(),
            ffprobe: self.ffprobe.as_deref().map(path_text).unwrap_or_default(),
        }
    }

    fn ffmpeg_path(&self) -> Result<&Path, String> {
        self.ffmpeg.as_deref().ok_or_else(|| {
            "未找到 ffmpeg：请安装 ffmpeg 并加入 PATH，或放到 C:\\ffmpeg\\bin".to_string()
        })
    }

    fn ffprobe_path(&self) -> Result<&Path, String> {
        self.ffprobe.as_deref().ok_or_else(|| {
            "未找到 ffprobe：它通常和 ffmpeg 在同一目录".to_string()
        })
    }

    /// 读取音频时长与原始采样率，用于进度计算和变调滤镜。
    pub fn probe(&self, input: &Path) -> Result<TrackInfo, String> {
        let ffprobe = self.ffprobe_path()?;
        let output = hidden_command(ffprobe)
            .args([
                "-v",
                "error",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(input)
            .output()
            .map_err(|error| format!("执行 ffprobe 失败：{error}"))?;

        if !output.status.success() {
            return Err(format!(
                "ffprobe 读取失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }

        let parsed: ProbeOutput = serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("解析 ffprobe 输出失败：{error}"))?;

        let duration = parsed
            .format
            .and_then(|format| format.duration)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0);

        let sample_rate = parsed
            .streams
            .unwrap_or_default()
            .into_iter()
            .find(|stream| stream.codec_type.as_deref() == Some("audio"))
            .and_then(|stream| stream.sample_rate)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(44_100);

        let name = input
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_text(input));

        let ext = input
            .extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        Ok(TrackInfo {
            path: path_text(input),
            name,
            duration,
            sample_rate,
            ext,
        })
    }

    /// 调用 ffmpeg 转换；`on_progress` 会被进度线程反复调用。
    pub fn convert(
        &self,
        input: &Path,
        speed: f64,
        pitch: bool,
        on_progress: Arc<dyn Fn(Progress) + Send + Sync>,
    ) -> Result<ConvertResult, String> {
        if !speed.is_finite() || !(MIN_SPEED..=MAX_SPEED).contains(&speed) {
            return Err(format!(
                "倍速需在 {MIN_SPEED}–{MAX_SPEED} 之间，当前为 {speed}"
            ));
        }

        let ffmpeg = self.ffmpeg_path()?.to_path_buf();
        let info = self.probe(input)?;
        let filter = build_filter(speed, pitch, info.sample_rate);
        let output = output_path(input, speed, pitch);

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("创建输出目录失败：{error}"))?;
        }
        let _ = fs::remove_file(&output);

        let mut command = hidden_command(&ffmpeg);
        command
            .arg("-hide_banner")
            .arg("-nostdin")
            .arg("-y")
            .arg("-i")
            .arg(input)
            .arg("-map")
            .arg("0:a:0")
            .arg("-map_metadata")
            .arg("0")
            .arg("-vn")
            .arg("-af")
            .arg(&filter)
            .arg("-progress")
            .arg("pipe:1")
            .arg("-nostats");

        match output.extension().and_then(|value| value.to_str()).unwrap_or("mp3") {
            "wav" => {
                command.args(["-c:a", "pcm_s16le"]);
            }
            "flac" => {
                command.args(["-c:a", "flac"]);
            }
            _ => {
                command.args(["-c:a", "libmp3lame", "-b:a", "192k"]);
            }
        }
        command.arg(&output);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        self.cancelled.store(false, Ordering::SeqCst);
        let mut child = command
            .spawn()
            .map_err(|error| format!("启动 ffmpeg 失败：{error}"))?;
        let stdout = child.stdout.take().ok_or("无法捕获 ffmpeg 输出")?;
        let stderr = child.stderr.take().ok_or("无法捕获 ffmpeg 日志")?;
        *self.child.lock().unwrap() = Some(child);

        let total = info.duration;
        let progress_callback = on_progress.clone();
        let progress_reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let value = line
                    .strip_prefix("out_time_us=")
                    .or_else(|| line.strip_prefix("out_time_ms="));
                if let Some(raw) = value {
                    if let Ok(micros) = raw.trim().parse::<u64>() {
                        let seconds = micros as f64 / 1_000_000.0;
                        let percent = if total > 0.0 {
                            (seconds / total * 100.0).min(99.9)
                        } else {
                            0.0
                        };
                        progress_callback(Progress {
                            percent,
                            seconds,
                            total,
                        });
                    }
                } else if line.trim() == "progress=end" {
                    progress_callback(Progress {
                        percent: 100.0,
                        seconds: total,
                        total,
                    });
                }
            }
        });

        let stderr_tail = Arc::new(Mutex::new(Vec::<String>::new()));
        let tail_writer = stderr_tail.clone();
        let error_reader = thread::spawn(move || {
            let mut text = String::new();
            let mut reader = BufReader::new(stderr);
            let _ = reader.read_to_string(&mut text);
            let lines: Vec<String> = text
                .lines()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect();
            let start = lines.len().saturating_sub(12);
            *tail_writer.lock().unwrap() = lines[start..].to_vec();
        });

        let status = loop {
            let mut guard = self.child.lock().unwrap();
            let Some(child) = guard.as_mut() else {
                drop(guard);
                let _ = fs::remove_file(&output);
                let _ = progress_reader.join();
                let _ = error_reader.join();
                return Err("已取消".to_string());
            };

            match child.try_wait() {
                Ok(Some(status)) => {
                    let _ = guard.take();
                    break status;
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = guard.take();
                    drop(guard);
                    let _ = fs::remove_file(&output);
                    let _ = progress_reader.join();
                    let _ = error_reader.join();
                    return Err(format!("等待 ffmpeg 退出失败：{error}"));
                }
            }

            drop(guard);
            thread::sleep(Duration::from_millis(100));
        };

        let _ = progress_reader.join();
        let _ = error_reader.join();

        if self.cancelled.load(Ordering::SeqCst) {
            let _ = fs::remove_file(&output);
            return Err("已取消".to_string());
        }

        if !status.success() {
            let _ = fs::remove_file(&output);
            let tail = stderr_tail.lock().unwrap().join("\n");
            return Err(format!(
                "ffmpeg 处理失败（退出码 {:?}）\n{tail}",
                status.code()
            ));
        }

        on_progress(Progress {
            percent: 100.0,
            seconds: total,
            total,
        });

        Ok(ConvertResult {
            output: path_text(&output),
            duration: total / speed,
        })
    }
}

/// 按 PATH → 常见安装目录的顺序查找可执行文件。
fn find_tool(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}.exe");
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
            let bare = dir.join(name);
            if bare.is_file() {
                return Some(bare);
            }
        }
    }

    for dir in ["C:\\ffmpeg\\bin", "D:\\ffmpeg\\bin", "E:\\ffmpeg\\bin"] {
        let candidate = PathBuf::from(dir).join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn hidden_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// 保持音高用 atempo；变调用 asetrate 改变播放采样率，再 aresample 回原采样率。
pub fn build_filter(speed: f64, pitch: bool, sample_rate: u32) -> String {
    if pitch {
        let rate = ((sample_rate as f64) * speed).round().clamp(1_000.0, 768_000.0) as u32;
        format!("asetrate={rate},aresample={sample_rate}")
    } else {
        atempo_chain(speed)
            .into_iter()
            .map(|factor| format!("atempo={}", trim_float(factor)))
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// 单段 atempo 只接受 0.5–2.0，超出范围时串联多段。
pub fn atempo_chain(mut speed: f64) -> Vec<f64> {
    if !speed.is_finite() || speed <= 0.0 {
        return vec![1.0];
    }
    let mut steps = Vec::new();
    while speed > 2.0 {
        steps.push(2.0);
        speed /= 2.0;
    }
    while speed < 0.5 {
        steps.push(0.5);
        speed /= 0.5;
    }
    steps.push(speed);
    steps
}

fn trim_float(value: f64) -> String {
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 输出到源文件旁的 output/，无损源保持 wav/flac，其余统一 mp3。
pub fn output_path(input: &Path, speed: f64, pitch: bool) -> PathBuf {
    let parent = input
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "audio".to_string());
    let source_ext = input
        .extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let ext = match source_ext.as_str() {
        "wav" => "wav",
        "flac" => "flac",
        _ => "mp3",
    };
    let label = trim_float(speed);
    let suffix = if pitch {
        format!("{label}x-pitch")
    } else {
        format!("{label}x")
    };

    let dir = parent.join("output");
    let mut candidate = dir.join(format!("{stem}.{suffix}.{ext}"));
    let mut index = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}.{suffix} ({index}).{ext}"));
        index += 1;
    }
    candidate
}

#[tauri::command]
pub fn ffmpeg_status(converter: State<'_, Converter>) -> FfmpegStatus {
    converter.status()
}

#[tauri::command]
pub fn probe_file(converter: State<'_, Converter>, path: String) -> Result<TrackInfo, String> {
    converter.probe(Path::new(&path))
}

#[tauri::command]
pub async fn pick_file() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter(
                "音频文件",
                &[
                    "mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "wma", "aiff", "ape",
                ],
            )
            .set_title("选择歌曲")
            .pick_file()
            .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|error| format!("打开文件对话框失败：{error}"))
}

#[tauri::command]
pub async fn start_convert(
    app: AppHandle,
    converter: State<'_, Converter>,
    path: String,
    speed: f64,
    pitch: bool,
) -> Result<ConvertResult, String> {
    let converter = converter.inner().clone();
    let progress_handle = app.clone();
    let on_progress: Arc<dyn Fn(Progress) + Send + Sync> = Arc::new(move |progress| {
        let _ = progress_handle.emit("convert-progress", progress);
    });

    tauri::async_runtime::spawn_blocking(move || {
        converter.convert(Path::new(&path), speed, pitch, on_progress)
    })
    .await
    .map_err(|error| format!("转换任务异常：{error}"))?
}

#[tauri::command]
pub fn cancel_convert(converter: State<'_, Converter>) -> Result<(), String> {
    converter.cancelled.store(true, Ordering::SeqCst);
    if let Some(mut child) = converter.child.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

#[tauri::command]
pub fn reveal_file(path: String) -> Result<(), String> {
    let mut command = hidden_command(Path::new("explorer.exe"));
    command.arg(format!("/select,{path}"));
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("打开资源管理器失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atempo_chain_stays_within_filter_limits() {
        for speed in [
            0.1, 0.2, 0.25, 0.4, 0.5, 0.75, 1.0, 1.25, 1.9, 2.0, 2.5, 3.0, 5.0, 8.0, 10.0,
        ] {
            let chain = atempo_chain(speed);
            assert!(!chain.is_empty());
            let product: f64 = chain.iter().product();
            assert!((product - speed).abs() < 1e-9, "speed {speed} -> {product}");
            for factor in &chain {
                assert!(
                    (0.5..=2.0).contains(factor),
                    "factor {factor} out of atempo range"
                );
            }
        }
    }

    #[test]
    fn filters_match_expected_syntax() {
        assert_eq!(build_filter(1.25, false, 44_100), "atempo=1.25");
        assert_eq!(build_filter(2.0, false, 44_100), "atempo=2");
        assert_eq!(build_filter(3.0, false, 44_100), "atempo=2,atempo=1.5");
        assert_eq!(
            build_filter(10.0, false, 44_100),
            "atempo=2,atempo=2,atempo=2,atempo=1.25"
        );
        assert_eq!(
            build_filter(0.1, false, 44_100),
            "atempo=0.5,atempo=0.5,atempo=0.5,atempo=0.8"
        );
        assert_eq!(
            build_filter(1.25, true, 44_100),
            "asetrate=55125,aresample=44100"
        );
        assert_eq!(
            build_filter(10.0, true, 48_000),
            "asetrate=480000,aresample=48000"
        );
    }

    #[test]
    fn output_path_routes_to_output_dir() {
        let wav = output_path(Path::new("C:\\music\\song.wav"), 1.25, false);
        assert!(wav.ends_with("output\\song.1.25x.wav"));

        let flac = output_path(Path::new("C:\\music\\song.flac"), 0.8, false);
        assert!(flac.ends_with("output\\song.0.8x.flac"));

        let mp3 = output_path(Path::new("C:\\music\\song.m4a"), 1.5, true);
        assert!(mp3.ends_with("output\\song.1.5x-pitch.mp3"));
    }
}
