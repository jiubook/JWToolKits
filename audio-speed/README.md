# 音频倍速（audio-speed）

一个小型桌面工具：把歌曲按指定倍速处理，底层调用本机 ffmpeg。

- **前端**：Vue 3 + Vite（`src/`）
- **后端**：Rust + Tauri 2（`src-tauri/`），负责探测 ffmpeg、读时长、调用转码、上报进度
- **产物**：原生窗口 exe，无浏览器依赖

> 本目录是 `JWToolKits` 里唯一需要构建的工程，和 `webs/` 下的零构建单文件页面无关。

## 前置条件

| 依赖 | 版本 | 说明 |
| --- | --- | --- |
| ffmpeg / ffprobe | 任意（需支持 `atempo`） | 需在 `PATH` 中，或放在 `C:\ffmpeg\bin`、`D:\ffmpeg\bin` |
| Node.js | 18+ | 仅用于前端构建 |
| Rust | 1.77+ | 需带 MSVC 工具链 |
| WebView2 | 已随 Win10/11 | 缺失时安装 Evergreen Runtime |

## 使用

```powershell
cd audio-speed
npm install
npm run tauri dev      # 开发模式（热更新）
npm run tauri build    # 打包 exe（--no-bundle 可跳过安装包）
```

产物在 `src-tauri/target/release/audio-speed.exe`。

> 首次构建需要联网下载 Rust crates。国内网络直连 crates.io 很慢，可临时在
> `audio-speed/.cargo/config.toml` 配置 rsproxy 镜像，构建完删除该文件（不要提交）。
> 已验证 `npm run tauri build -- --no-bundle` 会自带 `--features tauri/custom-protocol`，
> 产物加载内嵌资源（`http://tauri.localhost/`）而不是 devUrl。

界面操作：拖入歌曲或点击选择 → 填倍速（0.1–10.0）→ 选是否保持音高 → 开始转换。
输出写到源文件旁边的 `output/` 目录，不覆盖原文件。

## 处理逻辑

- **保持音高**（默认）：`atempo`，单段只吃 0.5–2.0，超出自动串联（如 3× = `atempo=2,atempo=1.5`，10× = 4 段）。
- **变调**（关闭“保持音高”）：`asetrate=原采样率×倍速,aresample=原采样率`，音高随速度变化。
- **极端倍速**：0.1×/10× 能用但有损——保持音高是多次 atempo 串联，变调是大幅改变采样率，音质必然下降。
- **输出格式**：源为 wav/flac 时保持原格式（不降质），其余统一 mp3 192k。
- **命名**：`歌曲.1.25x.mp3`；变调为 `歌曲.1.25x-pitch.mp3`；重名自动加 ` (2)`。
- **取消**：终止 ffmpeg 子进程并删除半成品文件。

## 验证

```powershell
cd src-tauri
cargo test                         # 滤镜链、输出路径、真实 2 秒正弦波冒烟测试
cargo clippy --all-targets         # 可选
```

冒烟测试会在系统临时目录生成测试音频，结束后清理；本机没有 ffmpeg 时自动跳过。

## 已知边界

- 只处理第一个音频流；视频文件会被当作音轨抽取。
- 倍速超出 0.1–10.0 会被拒绝（避免极端变调与超长转码）。
- 进度依赖 ffmpeg 的 `-progress pipe:1`，老版本只有 `out_time_ms`，已兼容。
