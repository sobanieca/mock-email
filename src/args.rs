//! Command line options of the server.

pub const DEFAULT_SMTP_PORT: u16 = 1025;
pub const DEFAULT_WEB_PORT: u16 = 8025;

#[derive(Debug, PartialEq)]
pub struct Options {
    pub smtp_port: u16,
    pub web_port: u16,
}

/// `--name=value`, or `--name value` / `-n value`.
pub fn take_value(
    args: &[String],
    index: &mut usize,
    long: &str,
    short: Option<&str>,
) -> Option<Result<String, String>> {
    let arg = &args[*index];
    if let Some(value) = arg.strip_prefix(&format!("{long}=")) {
        return Some(Ok(value.to_string()));
    }
    if arg != long && Some(arg.as_str()) != short {
        return None;
    }
    *index += 1;
    Some(
        args.get(*index)
            .filter(|value| !value.starts_with('-'))
            .cloned()
            .ok_or_else(|| format!("{arg} needs a value")),
    )
}

fn port(value: &str) -> Result<u16, String> {
    value
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| format!("Invalid port '{value}'"))
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        smtp_port: DEFAULT_SMTP_PORT,
        web_port: DEFAULT_WEB_PORT,
    };
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = take_value(args, &mut index, "--smtp-port", Some("-s")) {
            options.smtp_port = port(&value?)?;
        } else if let Some(value) = take_value(args, &mut index, "--port", Some("-p")) {
            options.web_port = port(&value?)?;
        } else {
            return Err(format!(
                "Unknown option '{}'. Run 'mock-email --help'",
                args[index]
            ));
        }
        index += 1;
    }
    if options.smtp_port == options.web_port {
        return Err("The SMTP port and the web port must differ".to_string());
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_options() {
        let options = parse(&args(&[])).unwrap();
        assert_eq!(
            options,
            Options {
                smtp_port: 1025,
                web_port: 8025,
            }
        );
        let options = parse(&args(&["-s", "2525", "--port=9000"])).unwrap();
        assert_eq!(
            options,
            Options {
                smtp_port: 2525,
                web_port: 9000,
            }
        );
        assert!(parse(&args(&["--keep", "5"])).is_err());
        assert!(parse(&args(&["-p"])).is_err());
        assert!(parse(&args(&["-p", "1025"])).is_err());
        assert!(parse(&args(&["--nope"])).is_err());
    }
}
