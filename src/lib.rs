use android_logger::Config;
use log::{error, info};
mod voice_record;
use voice_record::VoiceRecorder;
use std::sync::{Arc, Mutex};

// 全局录音器实例
lazy_static::lazy_static! {
    static ref RECORDER: Arc<Mutex<VoiceRecorder>> = Arc::new(Mutex::new(VoiceRecorder::new()));
}

slint::include_modules!();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) -> Result<(), anyhow::Error> {
    android_logger::init_once(
        Config::default()
            .with_max_level(log::LevelFilter::Debug)
            .with_tag("slint-app2"),
    );

    info!("Rust Android 应用启动了!");

    slint::android::init_with_event_listener(app, |event| eprintln!("got event {event:?}"))?;
    let ui = AppWindow::new()?;

    let request_increase_value = {
        let ui_handle = ui.as_weak();
        move || {
            let ui = ui_handle.unwrap();
            ui.set_counter(ui.get_counter() + 1);
        }
    };

    let request_decrease_value = {
        let ui_handle = ui.as_weak();
        move || {
            let ui = ui_handle.unwrap();
            ui.set_counter(ui.get_counter() - 1);
        }
    };

    let request_record = {
        let ui_handle = ui.as_weak();
        move || {
            let ui = ui_handle.unwrap();
            // 使用录音器开始或停止录音
            let mut recorder = RECORDER.lock().unwrap();
            if recorder.is_recording() {
                match recorder.stop_recording() {
                    Ok(_) => {
                        info!("录音已停止");
                        ui.set_counter(0);
                    }
                    Err(e) => {
                        error!("停止录音失败: {}", e);
                        ui.set_counter(-1);
                    }
                }
            } else {
                match recorder.start_recording("/data/data/com.yourapp.recorder/files/recording.wav") {
                    Ok(_) => {
                        info!("录音已开始");
                        ui.set_counter(1);
                    }
                    Err(e) => {
                        error!("开始录音失败: {}", e);
                        ui.set_counter(-1);
                    }
                }
            }
        }
    };

    ui.on_request_increase_value(request_increase_value);

    ui.on_request_decrease_value(request_decrease_value);

    ui.on_request_record(request_record);

    ui.run()?;

    Ok(())
}