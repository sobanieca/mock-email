mod app;
mod args;
mod colors;
mod commands;
mod context;
mod endpoints;
mod http;
mod json;
mod mailbox;
mod message;
mod settings;
mod skill;
mod smtp;
mod time;
mod ui_assets;
mod update;

use std::net::TcpListener;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP_TEXT: &str = include_str!("help.txt");

fn fail(message: &str) -> ! {
    eprintln!("{}", colors::red(message));
    std::process::exit(1);
}

fn listen(port: u16, what: &str, option: &str) -> TcpListener {
    TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|err| {
        fail(&format!(
            "Failed to listen for {what} on port {port}: {err}\nStart it on another port with {option} <port>"
        ))
    })
}

fn serve(args: &[String]) {
    let options = args::parse(args).unwrap_or_else(|message| fail(&message));
    let dir = settings::emails_dir().unwrap_or_else(|| fail("HOME is not set"));
    let smtp_listener = listen(options.smtp_port, "SMTP", "-s");
    let web_listener = listen(options.web_port, "the web page", "-p");
    mailbox::init(dir.clone());
    context::init(context::Context {
        smtp_port: options.smtp_port,
        web_port: options.web_port,
    });

    println!("{}", colors::bold(&format!("mock-email v{VERSION}")));
    println!();
    println!(
        "  Emails   {}",
        colors::bold(&format!("http://localhost:{}", options.web_port))
    );
    println!(
        "  SMTP     localhost:{} (no TLS, any login)",
        options.smtp_port
    );
    println!(
        "  HTTP     POST http://localhost:{}/api/emails",
        options.web_port
    );
    println!("  Folder   {} (the last {})", dir.display(), mailbox::KEEP);
    println!();
    println!("Read them here too: mock-email list, mock-email show <id>");
    println!();

    update::check_in_background();
    std::thread::spawn(move || smtp::serve(smtp_listener));
    http::serve(web_listener, app::handle);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("reset") => match settings::reset() {
            Ok(message) => println!("{message}"),
            Err(message) => fail(&message),
        },
        Some("update") => {
            if let Err(message) = update::execute() {
                fail(&message);
            }
        }
        Some("skill" | "skills") => {
            if let Err(message) = skill::execute(&args[1..]) {
                fail(&message);
            }
        }
        Some(command) if commands::COMMANDS.contains(&command) => {
            if let Err(message) = commands::execute(command, &args[1..]) {
                fail(&message);
            }
        }
        Some("-v" | "-V" | "--version" | "version") => println!("mock-email {VERSION}"),
        Some("-h" | "--help" | "help") => print!("{HELP_TEXT}"),
        _ => serve(&args),
    }
}
