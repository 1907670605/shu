fn main() {
    let root = std::env::var("NOVEL_HOME").unwrap();
    assert!(root.contains("studio-ui-"));
    let req: serde_json::Value = serde_json::from_reader(std::io::stdin()).unwrap();
    match novel_studio::call(req["name"].as_str().unwrap(), &req["args"], true) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
