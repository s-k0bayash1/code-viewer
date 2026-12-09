/// データベースへ接続する（net::client::connect と同じ名前）
pub fn connect(pool_size: u32) {
    let pool = vec![0; pool_size as usize];
    println!("pool: {}", pool.len());
}
