use std::path::PathBuf;

fn main() {
    let data_dir = std::env::temp_dir().join("lilyco-apk-desktop-dev");
    let bind = std::env::var("LAPK_BIND").unwrap_or_else(|_| "127.0.0.1:4820".to_string());
    match lapk_runtime::start_server(app::APP_NAME, &bind, &data_dir, app::WEB_ASSETS) {
        Ok(addr) => {
            println!("Lilyco APK desktop preview: http://{addr}/");
            println!("OpenAPI 3.1:                http://{addr}/openapi.json");
            println!(
                "Data dir:                   {}",
                PathBuf::from(&data_dir).display()
            );
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("启动本地服务失败: {e}");
            std::process::exit(1);
        }
    }
}
