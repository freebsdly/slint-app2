use cfg_if::cfg_if;

cfg_if! {
    if #[cfg(target_os = "android")] {
        use android_logger::Config;
        use log::{LevelFilter, debug, error, info};
        use chrono::Utc;
        use std::fs::{File, read_to_string};
        use std::fs;
        use std::io::Write;
        use android_permissions::{self as permissions, PermissionManager, Permission};
        use jni::objects::JObject;
        use jni::JavaVM;
    }
}

mod voice_record;

use std::env;
use std::sync::{Arc, Mutex};
use voice_record::VoiceRecorder;

// 全局录音器实例
lazy_static::lazy_static! {
    static ref RECORDER: Arc<Mutex<VoiceRecorder>> = Arc::new(Mutex::new(VoiceRecorder::new()));
}

slint::include_modules!();

#[cfg(target_os = "android")]
fn update_app_info(ui: &AppWindow, additional_info: &str) {
    let current_info = ui.get_app_info();
    let new_info = format!("{}\n{}", current_info, additional_info);
    ui.set_app_info(new_info.into());
}

#[cfg(target_os = "android")]
fn write_test_file(ui: &AppWindow, file_path: &str) {
    match File::create(&file_path) {
        Ok(mut file) => {
            let content = format!("应用启动时间: {}\n", Utc::now().to_rfc3339());
            if let Err(e) = file.write_all(content.as_bytes()) {
                error!("写入启动文件失败: {}", e);
                update_app_info(ui, &format!("写入启动文件失败: {}\n", e));
            } else {
                info!("成功创建启动文件: {}", file_path);
                update_app_info(ui, &format!("成功创建启动文件: {}\n", file_path));
            }
        }
        Err(e) => {
            error!("创建启动文件失败: {}", e);
            update_app_info(ui, &format!("创建启动文件失败: {}\n", e));
        }
    };
}

#[cfg(target_os = "android")]
fn list_work_dirs(ui: &AppWindow) {
    // 获取当前工作目录并添加到应用信息中
    match env::current_dir() {
        Ok(current_dir) => {
            let dir_str = current_dir.to_string_lossy().to_string();
            update_app_info(&ui, &format!("工作目录: {}\n", dir_str));
            info!("当前工作目录: {}", dir_str);

            // 读取并添加工作目录的内容（限制为前10个项目）
            match fs::read_dir(&current_dir) {
                Ok(entries) => {
                    update_app_info(&ui, "\n目录内容:\n");
                    let mut count = 0;

                    for entry in entries {
                        if count >= 10 {
                            update_app_info(&ui, "  ...\n");
                            break;
                        }

                        if let Ok(entry) = entry {
                            if let Some(file_name) = entry.file_name().to_str() {
                                update_app_info(&ui, &format!("  {}\n", file_name));
                                count += 1;
                            }
                        }
                    }
                }
                Err(e) => {
                    error!("无法读取目录内容: {}", e);
                    update_app_info(&ui, &format!("\n无法读取目录内容: {}\n", e));
                }
            }
        }
        Err(e) => {
            error!("无法获取当前工作目录: {}", e);
            update_app_info(&ui, &format!("无法获取工作目录: {}\n", e));
        }
    }
}

#[cfg(target_os = "android")]
fn read_file_content(ui: &AppWindow, file_path: &str) {
    // 添加文件内容信息
    update_app_info(&ui, "\n文件内容:\n");
    match read_to_string(file_path) {
        Ok(content) => {
            update_app_info(&ui, &format!("{}\n", content));
            info!("成功读取文件内容: {}", file_path);
        }
        Err(e) => {
            error!("读取文件失败 {}: {}", file_path, e);
            update_app_info(&ui, &format!("无法读取文件内容: {}\n", e));
        }
    }
}

#[cfg(target_os = "android")]
async fn check_and_request_permissions(
    app: slint::android::AndroidApp,
    permission: &Permission,
) -> Result<(), anyhow::Error> {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as _) }.expect("Failed to get JavaVM");
    let activity_obj = unsafe { JObject::from_raw(app.activity_as_ptr() as *mut _) };
    let manager = match PermissionManager::create(vm, activity_obj) {
        Ok(manager) => manager,
        Err(e) => {
            error!("get permission manager failed, {:?}", e);
            return Err(anyhow::anyhow!(e.to_string()));
        }
    };
    let permission_name = permission.as_str().to_string();
    return match &manager.check(permission) {
        Ok(has_permission) => {
            if *has_permission {
                info!("已获取权限: {}", permission_name);
                return Ok(());
            }
            let request = manager.request(&[permission]);
            match request {
                Ok(grants) => {
                    if let Some(granted) = grants.get(permission.as_str()) {
                        if *granted {
                            info!("已获取权限: {}", permission_name);
                            Ok(())
                        } else {
                            error!("权限被拒绝: {}", permission_name);
                            Err(anyhow::anyhow!("权限被拒绝"))
                        }
                    } else {
                        error!("权限被拒绝: {}", permission_name);
                        Err(anyhow::anyhow!("权限被拒绝"))
                    }
                }
                Err(e) => {
                    error!("请求权限时出错: {}", e.to_string());
                    Err(anyhow::anyhow!(e.to_string()))
                }
            }
        }
        Err(e) => {
            error!("check permission failed, {:?}", e);
            Err(anyhow::anyhow!(e.to_string()))
        }
    };
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) -> Result<(), anyhow::Error> {
    android_logger::init_once(
        Config::default()
            .with_max_level(LevelFilter::Trace)
            .with_tag("slint-app2"),
    );

    slint::android::init_with_event_listener(app.clone(), |event| {
        debug!("收到事件: {:?}", event);
    })?;

    let ui = AppWindow::new()?;
    let file_path = "/storage/emulated/0/Android/data/top.qinhuajun.slint_app2/startup_test.txt";

    write_test_file(&ui, file_path);
    list_work_dirs(&ui);

    read_file_content(&ui, file_path);

    update_app_info(&ui, "\n事件日志:\n应用启动完成\n");

    // 创建事件处理回调
    let ui_handle = ui.as_weak();
    let event_received = move |event_text: slint::SharedString| {
        let ui = ui_handle.unwrap();
        update_app_info(&ui, &event_text);
    };

    let ui_handle = ui.as_weak();
    let request_increase_value = move || {
        debug!("点击增加按钮");
        let ui = ui_handle.unwrap();
        let current_value = ui.get_counter();
        ui.set_counter(current_value + 1);

        // 当计数器增加时，添加事件到应用信息中
        update_app_info(&ui, &format!("计数器增加: {}", current_value + 1));
    };

    let ui_handle = ui.as_weak();
    let request_decrease_value = move || {
        debug!("点击减少按钮");
        let ui = ui_handle.unwrap();
        let current_value = ui.get_counter();
        ui.set_counter(current_value - 1);

        // 当计数器减少时，添加事件到应用信息中
        update_app_info(&ui, &format!("计数器减少: {}", current_value - 1));
    };

    let ui_handle = ui.as_weak();
    let request_record = move || {
        debug!("点击录音按钮");
        let ui = ui_handle.unwrap();
        let app = app.clone();
        slint::spawn_local(async move {
            match check_and_request_permissions(app, &permissions::RECORD_AUDIO).await {
                Ok(_) => {
                    info!("已获取录音权限");
                    update_app_info(&ui, "已获取录音权限");
                    start_or_stop_recording(ui);
                }
                Err(e) => {
                    error!("获取录音权限失败: {}", e);
                    update_app_info(&ui, &format!("获取录音权限失败: {}", e));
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

#[cfg(target_os = "android")]
fn start_or_stop_recording(ui: AppWindow) {
    // 使用录音器开始或停止录音
    let mut recorder = RECORDER.lock().unwrap();
    if recorder.is_recording() {
        match recorder.stop_recording() {
            Ok(_) => {
                info!("录音已停止");
                update_app_info(&ui, "录音已停止");
            }
            Err(e) => {
                error!("停止录音失败: {}", e);
                update_app_info(&ui, &format!("停止录音失败: {}", e));
            }
        }
    } else {
        match recorder.start_recording(
            "/storage/emulated/0/Android/data/top.qinhuajun.slint_app2/recording.wav",
        ) {
            Ok(_) => {
                info!("录音已开始");
                update_app_info(&ui, "录音已开始");
            }
            Err(e) => {
                error!("开始录音失败: {}", e);
                update_app_info(&ui, &format!("开始录音失败: {}", e));
            }
        }
    }
}
