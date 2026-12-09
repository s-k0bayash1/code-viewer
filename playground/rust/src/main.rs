mod db;
mod net;

use crate::net::client::{connect, Session as NetSession};

fn main() {
    let retries = 3;
    let session = connect("example.com", retries);
    let retries = retries * 2;
    let label = |s: &NetSession| format!("{}:{}", s.host, retries);
    if let Some(name) = session.user.clone() {
        println!("{} {}", label(&session), name);
    }
    db::connect(retries);
}
