pub struct Session {
    pub host: String,
    pub user: Option<String>,
}

/// ホストへ接続する
pub fn connect(host: &str, retries: u32) -> Session {
    for attempt in 0..retries {
        log(host, attempt);
    }
    Session {
        host: host.to_string(),
        user: None,
    }
}

fn log(host: &str, attempt: u32) {
    println!("{host} #{attempt}");
}
