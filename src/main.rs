#![forbid(unsafe_code)]
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("pid") if args.len() > 2 => {
            if let Ok(pid) = args[2].parse::<u32>() {
                match session_isolation::inspect(pid) {
                    Some(i) => {
                        println!("pid {} namespaces:", i.pid);
                        for (t, v) in &i.namespaces {
                            println!("  {t}: {v}");
                        }
                    }
                    None => println!("cannot inspect pid {pid}"),
                }
            }
        }
        Some("isolated") => {
            for (pid, n) in session_isolation::isolated_processes() {
                println!("pid {pid}: {n} isolated ns");
            }
        }
        _ => {
            let (me, init) = session_isolation::self_and_init();
            println!("self pid={} namespaces={}", me.pid, me.namespaces.len());
            for (t, v) in &me.namespaces {
                println!("  {t}: {v}");
            }
            println!("init readable={}", !init.namespaces.is_empty());
        }
    }
}
