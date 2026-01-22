use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::sleep;

const AW_HOST: &str = "http://127.0.0.1:5600";
const REMOTE_FILE_URL: &str = "https://#/live-status/status.json";
const AUTH_USER: &str = "#";
const AUTH_PASS: &str = "#";
const PUSH_INTERVAL_SECONDS: u64 = 5;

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
    let url = format!("{}/api/0/buckets/{}/events?limit=1", AW_HOST, bucket_id);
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
    match client
        .put(REMOTE_FILE_URL)
        .basic_auth(AUTH_USER, Some(AUTH_PASS))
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

    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let hostname_raw = hostname::get()
        .map(|h| h.into_string().unwrap_or_else(|_| "unknown".to_string()))
        .unwrap_or_else(|_| "unknown".to_string());
    let bucket_id = format!("aw-watcher-window_{}", hostname_raw);

    println!("监听 Bucket ID: {}", bucket_id);
    println!("推送目标 URL: {}", REMOTE_FILE_URL);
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

        sleep(Duration::from_secs(PUSH_INTERVAL_SECONDS)).await;
    }
}
