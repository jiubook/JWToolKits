pub mod audio;

pub fn run() {
    tauri::Builder::default()
        .manage(audio::Converter::new())
        .invoke_handler(tauri::generate_handler![
            audio::ffmpeg_status,
            audio::pick_file,
            audio::probe_file,
            audio::start_convert,
            audio::cancel_convert,
            audio::reveal_file,
        ])
        .run(tauri::generate_context!())
        .expect("启动 Tauri 应用失败");
}
