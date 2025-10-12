#[cfg(target_os = "android")]
pub mod android {
    use android_logger::Config;
    use log::{LevelFilter, error, info};
    use chrono::Utc;
    use std::fs::{File, read_to_string, read_dir};
    use std::env;
    use std::io::Write;
    use android_permissions::{PermissionManager, Permission};
    use jni::objects::JObject;
    use jni::JavaVM;
    
    pub fn init_logger() {
        android_logger::init_once(
            Config::default()
                .with_max_level(LevelFilter::Trace)
                .with_tag("slint-app2"),
        );
    }
    
    pub fn update_app_info(ui: &crate::AppWindow, additional_info: &str) {
        let current_info = ui.get_app_info();
        let new_info = format!("{}\n{}", current_info, additional_info);
        ui.set_app_info(new_info.into());
    }
    
    pub fn write_test_file(ui: &crate::AppWindow, file_path: &str) {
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
    
    pub fn list_work_dirs(ui: &crate::AppWindow) {
        // 获取当前工作目录并添加到应用信息中
        match env::current_dir() {
            Ok(current_dir) => {
                let dir_str = current_dir.to_string_lossy().to_string();
                update_app_info(&ui, &format!("工作目录: {}\n", dir_str));
                info!("当前工作目录: {}", dir_str);
    
                // 读取并添加工作目录的内容（限制为前10个项目）
                match read_dir(&current_dir) {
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
    
    pub fn read_file_content(ui: &crate::AppWindow, file_path: &str) {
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
    
    pub async fn check_and_request_permissions(
        app: slint::android::AndroidApp,
        permission: &Permission,
        ui: &crate::AppWindow,
    ) -> Result<(), anyhow::Error> {
        // 设置权限请求状态
        ui.set_is_requesting_permission(true);
        
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as _) }.expect("Failed to get JavaVM");
        let activity_obj = unsafe { JObject::from_raw(app.activity_as_ptr() as *mut _) };
        let manager = match PermissionManager::create(vm, activity_obj) {
            Ok(manager) => manager,
            Err(e) => {
                error!("get permission manager failed, {:?}", e);
                ui.set_is_requesting_permission(false);
                return Err(anyhow::anyhow!(e.to_string()));
            }
        };
        let permission_name = permission.as_str().to_string();
        let result = match &manager.check(permission) {
            Ok(has_permission) => {
                if *has_permission {
                    info!("已获取权限: {}", permission_name);
                    Ok(())
                } else {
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
            }
            Err(e) => {
                error!("check permission failed, {:?}", e);
                Err(anyhow::anyhow!(e.to_string()))
            }
        };
        
        // 重置权限请求状态
        ui.set_is_requesting_permission(false);
        result
    }
    
    pub fn start_or_stop_recording(ui: &crate::AppWindow) {
        // 使用录音器开始或停止录音
        let mut recorder = crate::RECORDER.lock().unwrap();
        if recorder.is_recording() {
            match recorder.stop_recording() {
                Ok(_) => {
                    info!("录音已停止");
                    update_app_info(ui, "录音已停止");
                    ui.set_is_recording(false);
                }
                Err(e) => {
                    error!("停止录音失败: {}", e);
                    update_app_info(ui, &format!("停止录音失败: {}", e));
                }
            }
        } else {
            match recorder.start_recording(
                "/storage/emulated/0/Android/data/top.qinhuajun.slint_app2/recording.wav",
            ) {
                Ok(_) => {
                    info!("录音已开始");
                    update_app_info(ui, "录音已开始");
                    ui.set_is_recording(true);
                }
                Err(e) => {
                    error!("开始录音失败: {}", e);
                    update_app_info(ui, &format!("开始录音失败: {}", e));
                }
            }
        }
    }
}