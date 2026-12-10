mod format;
mod launch_agent;
mod model;
mod providers;
mod ui;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--dump-json") {
        let snapshot = providers::fetch_all();
        println!(
            "{}",
            serde_json::to_string_pretty(&snapshot).expect("serialize snapshot")
        );
        return;
    }

    ui::run();
}
