# jen pro měření: program každých 0,3 s spustí skript z /tmp/pad.js; měřítko displeje 2 (Retina)
p = "app/src-tauri/src/lib.rs"
s = open(p).read()
hook = '''
            {
                use tauri::Manager;
                let w = app.get_webview_window("main").unwrap();
                let _ = w.set_size(tauri::LogicalSize::new(1440.0, 900.0));
                let _ = w.set_position(tauri::LogicalPosition::new(0.0, 30.0));
                let scale: f64 = std::env::var("PAD_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                if scale > 0.0 { let _ = w.with_webview(move |v| unsafe {
                    let view = v.inner() as *mut objc2::runtime::AnyObject;
                    let _: () = objc2::msg_send![view, _setOverrideDeviceScaleFactor: scale];
                }); }
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    if let Ok(js) = std::fs::read_to_string("/tmp/pad.js") {
                        let _ = std::fs::remove_file("/tmp/pad.js");
                        let _ = w.eval(&js);
                    }
                });
            }
'''
k = "            features::support::start();\n"
assert k in s
open(p, "w").write(s.replace(k, k + hook, 1))
