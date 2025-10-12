use cfg_if::cfg_if;

cfg_if! {
    if #[cfg(target_os = "android")] {
        use log::{debug, error, info};
        use android_permissions as permissions;
    }
}

mod voice_record;
mod platform;

use std::sync::{Arc, Mutex};
use voice_record::VoiceRecorder;

// 全局录音器实例
lazy_static::lazy_static! {
    static ref RECORDER: Arc<Mutex<VoiceRecorder>> = Arc::new(Mutex::new(VoiceRecorder::new()));
}

slint::include_modules!();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) -> Result<(), anyhow::Error> {
    platform::android::init_logger();
    
    slint::android::init_with_event_listener(app.clone(), |event| {
        debug!("收到事件: {:?}", event);
    })?;

    let ui = AppWindow::new()?;
    let file_path = "/storage/emulated/0/Android/data/top.qinhuajun.slint_app2/startup_test.txt";

    platform::android::write_test_file(&ui, file_path);
    platform::android::list_work_dirs(&ui);

    platform::android::read_file_content(&ui, file_path);

    platform::android::update_app_info(&ui, "\n事件日志:\n应用启动完成\n");

    // 创建事件处理回调
    let ui_handle = ui.as_weak();
    let event_received = move |event_text: slint::SharedString| {
        let ui = ui_handle.unwrap();
        platform::android::update_app_info(&ui, &event_text);
    };

    let ui_handle = ui.as_weak();
    let request_increase_value = move || {
        debug!("点击增加按钮");
        let ui = ui_handle.unwrap();
        let current_value = ui.get_counter();
        ui.set_counter(current_value + 1);

        // 当计数器增加时，添加事件到应用信息中
        platform::android::update_app_info(&ui, &format!("计数器增加: {}", current_value + 1));
    };

    let ui_handle = ui.as_weak();
    let request_decrease_value = move || {
        debug!("点击减少按钮");
        let ui = ui_handle.unwrap();
        let current_value = ui.get_counter();
        ui.set_counter(current_value - 1);

        // 当计数器减少时，添加事件到应用信息中
        platform::android::update_app_info(&ui, &format!("计数器减少: {}", current_value - 1));
    };

    let ui_handle = ui.as_weak();
    let request_record = move || {
        debug!("点击录音按钮");
        let ui = ui_handle.unwrap();
        let app = app.clone();
        let recorder = RECORDER.clone();
        slint::spawn_local(async move {
            match platform::android::check_and_request_permissions(app, &permissions::RECORD_AUDIO).await {
                Ok(_) => {
                    info!("已获取录音权限");
                    platform::android::update_app_info(&ui, "已获取录音权限");
                    platform::android::start_or_stop_recording(ui, &recorder);
                }
                Err(e) => {
                    error!("获取录音权限失败: {}", e);
                    platform::android::update_app_info(&ui, &format!("获取录音权限失败: {}", e));
                }
            }
        })
        .unwrap();
    };

    ui.on_request_increase_value(request_increase_value);
    ui.on_request_decrease_value(request_decrease_value);
    ui.on_request_record(request_record);

    // 注册事件回调
    ui.on_event_received(event_received);

    debug!("开始运行UI");
    ui.run()?;
    debug!("UI运行结束");

    Ok(())
}