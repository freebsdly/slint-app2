slint::include_modules!();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) -> Result<(), slint::PlatformError> {
    slint::android::init(app).unwrap();
    let ui = AppWindow::new()?;

    let request_increase_value =  {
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

    ui.on_request_increase_value(request_increase_value);

    ui.on_request_decrease_value(request_decrease_value);

    ui.run()
}
