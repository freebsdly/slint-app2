use android_logger::Config;
use log::{LevelFilter, debug, error, info, trace, warn};
mod voice_record;
use std::sync::{Arc, Mutex};
use voice_record::VoiceRecorder;
// 添加文件操作相关引入
use chrono::Utc;
use std::fs::{File, read_to_string};
use std::io::Write;
use std::path::Path;
// 添加获取当前目录的引入
use std::env;
// 添加读取目录内容的引入
use std::fs;

// 全局录音器实例
lazy_static::lazy_static! {
    static ref RECORDER: Arc<Mutex<VoiceRecorder>> = Arc::new(Mutex::new(VoiceRecorder::new()));
}

slint::include_modules!();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) -> Result<(), anyhow::Error> {
    // 更全面的日志初始化配置
    android_logger::init_once(
        Config::default()
            .with_max_level(LevelFilter::Trace)
            .with_tag("slint-app2"),
    );

    // 在应用启动时创建一个文件来验证应用是否正常运行
    let file_path = "./files/startup_test.txt";
    let file_write_result = match File::create(&file_path) {
        Ok(mut file) => {
            let content = format!("应用启动时间: {}\n", Utc::now().to_rfc3339());
            if let Err(e) = file.write_all(content.as_bytes()) {
                error!("写入启动文件失败: {}", e);
                Err(e)
            } else {
                info!("成功创建启动文件: {}", file_path);
                Ok(())
            }
        }
        Err(e) => {
            error!("创建启动文件失败: {}", e);
            Err(e)
        }
    };

    // 使用多种日志级别确保能看到输出
    trace!("[TRACE] Rust Android 应用开始启动!");
    debug!("[DEBUG] Rust Android 应用开始启动!");
    info!("[INFO] ===============================");
    info!("[INFO] Rust Android 应用启动了!");
    info!("[INFO] ===============================");
    warn!("[WARN] Rust Android 应用开始启动!");
    error!("[ERROR] Rust Android 应用开始启动!");

    // 添加调试信息
    debug!("开始初始化Slint Android应用");

    slint::android::init_with_event_listener(app, |event| {
        debug!("收到事件: {:?}", event);
    })?;

    debug!("Slint Android初始化完成");

    let ui = AppWindow::new()?;
    debug!("UI界面创建完成");

    // 构建应用信息字符串
    let mut app_info = String::new();
    
    // 获取当前工作目录并添加到应用信息中
    match env::current_dir() {
        Ok(current_dir) => {
            let dir_str = current_dir.to_string_lossy().to_string();
            app_info.push_str(&format!("工作目录: {}\n", dir_str));
            info!("当前工作目录: {}", dir_str);
            
            // 读取并添加工作目录的内容（限制为前10个项目）
            match fs::read_dir(&current_dir) {
                Ok(entries) => {
                    app_info.push_str("\n目录内容:\n");
                    let mut count = 0;
                    
                    for entry in entries {
                        if count >= 10 {
                            app_info.push_str("  ...\n");
                            break;
                        }
                        
                        if let Ok(entry) = entry {
                            if let Some(file_name) = entry.file_name().to_str() {
                                app_info.push_str(&format!("  {}\n", file_name));
                                count += 1;
                            }
                        }
                    }
                }
                Err(e) => {
                    error!("无法读取目录内容: {}", e);
                    app_info.push_str(&format!("\n无法读取目录内容: {}\n", e));
                }
            }
        }
        Err(e) => {
            error!("无法获取当前工作目录: {}", e);
            app_info.push_str(&format!("无法获取工作目录: {}\n", e));
        }
    }
    
    // 添加文件内容信息
    app_info.push_str("\n文件内容:\n");
    if file_write_result.is_ok() {
        match read_to_string(file_path) {
            Ok(content) => {
                app_info.push_str(&format!("{}\n", content));
                info!("成功读取文件内容: {}", file_path);
            }
            Err(e) => {
                error!("读取文件失败 {}: {}", file_path, e);
                app_info.push_str(&format!("无法读取文件内容: {}\n", e));
            }
        }
    } else {
        app_info.push_str("文件写入失败，无法读取内容\n");
    }
    
    // 添加事件日志标题
    app_info.push_str("\n事件日志:\n应用启动完成\n");
    
    // 在UI中显示所有信息
    ui.set_app_info(app_info.into());

    // 创建事件处理回调
    let event_received = {
        let ui_handle = ui.as_weak();
        move |event_text: slint::SharedString| {
            let ui = ui_handle.unwrap();
            let current_info = ui.get_app_info();
            let new_info = format!("{}\n{}", current_info, event_text);
            ui.set_app_info(new_info.into());
        }
    };

    let request_increase_value = {
        let ui_handle = ui.as_weak();
        move || {
            debug!("点击增加按钮");
            let ui = ui_handle.unwrap();
            let current_value = ui.get_counter();
            ui.set_counter(current_value + 1);
            
            // 当计数器增加时，添加事件到应用信息中
            let event_text = format!("计数器增加: {}", current_value + 1);
            let current_info = ui.get_app_info();
            let new_info = format!("{}\n{}", current_info, event_text);
            ui.set_app_info(new_info.into());
        }
    };

    let request_decrease_value = {
        let ui_handle = ui.as_weak();
        move || {
            debug!("点击减少按钮");
            let ui = ui_handle.unwrap();
            let current_value = ui.get_counter();
            ui.set_counter(current_value - 1);
            
            // 当计数器减少时，添加事件到应用信息中
            let event_text = format!("计数器减少: {}", current_value - 1);
            let current_info = ui.get_app_info();
            let new_info = format!("{}\n{}", current_info, event_text);
            ui.set_app_info(new_info.into());
        }
    };

    let request_record = {
        let ui_handle = ui.as_weak();
        move || {
            debug!("点击录音按钮");
            let ui = ui_handle.unwrap();
            // 使用录音器开始或停止录音
            let mut recorder = RECORDER.lock().unwrap();
            if recorder.is_recording() {
                match recorder.stop_recording() {
                    Ok(_) => {
                        info!("录音已停止");
                        let current_info = ui.get_app_info();
                        let new_info = format!("{}\n录音已停止", current_info);
                        ui.set_app_info(new_info.into());
                    }
                    Err(e) => {
                        error!("停止录音失败: {}", e);
                        let current_info = ui.get_app_info();
                        let new_info = format!("{}\n停止录音失败: {}", current_info, e);
                        ui.set_app_info(new_info.into());
                    }
                }
            } else {
                match recorder
                    .start_recording("/data/data/com.yourapp.recorder/files/recording.wav")
                {
                    Ok(_) => {
                        info!("录音已开始");
                        let current_info = ui.get_app_info();
                        let new_info = format!("{}\n录音已开始", current_info);
                        ui.set_app_info(new_info.into());
                    }
                    Err(e) => {
                        error!("开始录音失败: {}", e);
                        let current_info = ui.get_app_info();
                        let new_info = format!("{}\n开始录音失败: {}", current_info, e);
                        ui.set_app_info(new_info.into());
                    }
                }
            }
        }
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