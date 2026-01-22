use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::Duration;
use tokio::time::sleep;

#[derive(Deserialize, Debug, Clone)]
struct Config {
    aw_host: String,
    remote_file_url: String,
    auth_user: String,
    auth_pass: String,
    push_interval_seconds: u64,
}

fn load_config() -> Result<Config, Box<dyn std::error::Error>> {
    let path = "config.toml";

    if !std::path::Path::new(path).exists() {
        let example =
            "aw_host = \"http://127.0.0.1:5600\"\nremote_file_url = \"https://example.com/live-status/status.json\"\nauth_user = \"admin\"\nauth_pass = \"change-me\"\npush_interval_seconds = 5\n";
        fs::write(path, example).map_err(|e| {
            format!(
                "未找到 config.toml，尝试创建示例文件失败: {} (请检查目录权限/工作目录)",
                e
            )
        })?;
        println!("[Info] 未找到 config.toml，已自动生成示例文件。请按需修改后重新运行。");
    }

    let raw = fs::read_to_string(path)
        .map_err(|e| format!("读取 config.toml 失败 (请确认工作目录下存在该文件): {}", e))?;
    let cfg: Config = toml::from_str(&raw)
        .map_err(|e| format!("解析 config.toml 失败 (请检查 TOML 格式): {}", e))?;
    Ok(cfg)
}

#[derive(Deserialize, Debug)]
struct AwEventData {
    app: String,
    title: String,
}

#[derive(Deserialize, Debug)]
struct AwEvent {
    data: AwEventData,
}

#[derive(Serialize, Debug)]
struct PushPayload {
    app: String,
    title: String,
    timestamp: i64,
}

async fn get_current_activity(client: &Client, bucket_id: &str) -> Option<(String, String)> {
    let cfg = match load_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("[Error] {}", e);
            return None;
        }
    };

    let url = format!("{}/api/0/buckets/{}/events?limit=1", cfg.aw_host, bucket_id);
    match client.get(&url).send().await {
        Ok(resp) => {
            if resp.status().is_success() {
                match resp.json::<Vec<AwEvent>>().await {
                    Ok(events) => {
                        if let Some(event) = events.first() {
                            return Some((event.data.app.clone(), event.data.title.clone()));
                        }
                    }
                    Err(e) => {
                        eprintln!("[Error] 解析 ActivityWatch JSON 失败: {}", e);
                    }
                }
            } else {
                eprintln!("[Warning] ActivityWatch 返回状态码: {}", resp.status());
            }
        }
        Err(e) => {
            eprintln!(
                "[Error] 连接 ActivityWatch 失败 (请确认 AW 是否运行): {}",
                e
            );
        }
    }
    None
}

fn privacy_filter(app: String, title: String) -> (String, String) {
    let mut app = app;

    let app_lower = app.to_lowercase();
    if app_lower.ends_with(".exe") && app.len() >= 4 {
        app.truncate(app.len() - 4);
    }

    let app_lower = app.to_lowercase();
    let title_lower = title.to_lowercase();

    if title_lower.contains("password")
        || title_lower.contains("bank")
        || title_lower.contains("alipay")
        || title_lower.contains("admin")
        || title_lower.contains("私密")
    {
        return ("Restricted Mode".to_string(), "Content Hidden".to_string());
    }

    if app_lower.contains("chrome")
        || app_lower.contains("edge")
        || app_lower.contains("firefox")
        || app_lower.contains("safari")
    {
        return (app, "Browsing the Web".to_string());
    }

    if app_lower.contains("code")
        || app_lower.contains("rust")
        || app_lower.contains("idea")
        || app_lower.contains("terminal")
        || app_lower.contains("powershell")
    {
        return (app, title);
    }

    (app, title)
}

async fn upload_status(client: &Client, payload: &PushPayload) {
    let cfg = match load_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("[Error] {}", e);
            return;
        }
    };

    match client
        .put(cfg.remote_file_url)
        .basic_auth(cfg.auth_user, Some(cfg.auth_pass))
        .json(payload)
        .send()
        .await
    {
        Ok(resp) => {
            if resp.status().is_success() {
                println!(
                    "[Success] 上传成功 | App: {} | Title: {}",
                    payload.app, payload.title
                );
            } else {
                eprintln!(
                    "[Fail] 上传被拒绝 | 状态码: {} | 请检查 Nginx 密码或路径权限",
                    resp.status()
                );
            }
        }
        Err(e) => {
            eprintln!("[Error] 网络请求失败: {}", e);
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== ActivityWatch Nginx Pusher 启动 ===");

    let cfg = load_config()?;

    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let hostname_raw = hostname::get()
        .map(|h| h.into_string().unwrap_or_else(|_| "unknown".to_string()))
        .unwrap_or_else(|_| "unknown".to_string());
    let bucket_id = format!("aw-watcher-window_{}", hostname_raw);

    println!("监听 Bucket ID: {}", bucket_id);
    println!("推送目标 URL: {}", cfg.remote_file_url);
    println!("---------------------------------------");

    loop {
        if let Some((raw_app, raw_title)) = get_current_activity(&client, &bucket_id).await {
            let (safe_app, safe_title) = privacy_filter(raw_app, raw_title);
            let payload = PushPayload {
                app: safe_app,
                title: safe_title,
                timestamp: Utc::now().timestamp(),
            };
            upload_status(&client, &payload).await;
        } else {
        }

        sleep(Duration::from_secs(cfg.push_interval_seconds)).await;
    }
}
