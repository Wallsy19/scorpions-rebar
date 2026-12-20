//! Measures a running program's frame rate, to compare with another tool. As administrator:
//! `measure <process number> <seconds> <file for the result>`.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = games::fps::measure(a[0].parse().unwrap(), Duration::from_secs(a[1].parse().unwrap()), &AtomicBool::new(false));
    std::fs::write(&a[2], format!("{r:?}\n")).unwrap();
}
