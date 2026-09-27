//! Interactive slash-command parsing (product-brief subset).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlashCommand {
    /// `/mode <name>` — switch session mode
    Mode(String),
    /// `/harness <name>` — switch session harness
    Harness(String),
    /// `/modes` — list modes
    Modes,
    /// `/harnesses` — list harnesses
    Harnesses,
    /// `/quit` / `/exit` / `/q`
    Quit,
    /// `/help`
    Help,
    /// `/approve` stub helper text
    ApproveHelp,
    /// Unknown `/…`
    Unknown(String),
}

/// Parse a line that starts with `/`. Returns `None` if the line is not a slash command.
pub fn parse_slash(line: &str) -> Option<SlashCommand> {
    let trimmed = line.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let rest = trimmed[1..].trim();
    if rest.is_empty() {
        return Some(SlashCommand::Unknown(String::new()));
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let cmd = parts.next().unwrap_or("").to_ascii_lowercase();
    let arg = parts.next().map(str::trim).filter(|s| !s.is_empty());

    Some(match cmd.as_str() {
        "mode" => match arg {
            Some(name) => SlashCommand::Mode(name.to_string()),
            None => SlashCommand::Unknown("mode".into()),
        },
        "harness" => match arg {
            Some(name) => SlashCommand::Harness(name.to_string()),
            None => SlashCommand::Unknown("harness".into()),
        },
        "modes" => SlashCommand::Modes,
        "harnesses" => SlashCommand::Harnesses,
        "quit" | "exit" | "q" => SlashCommand::Quit,
        "help" | "?" => SlashCommand::Help,
        "approve" => SlashCommand::ApproveHelp,
        other => SlashCommand::Unknown(other.to_string()),
    })
}

pub fn help_text() -> &'static str {
    "slash commands:\n  /mode <name>       set mode\n  /harness <name>    set harness\n  /modes             list modes\n  /harnesses         list harnesses\n  /quit              exit\n  /help              this help\n\nType a prompt (no leading /) to run the current harness."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mode_harness_quit() {
        assert_eq!(
            parse_slash("/mode plan"),
            Some(SlashCommand::Mode("plan".into()))
        );
        assert_eq!(
            parse_slash("  /harness review  "),
            Some(SlashCommand::Harness("review".into()))
        );
        assert_eq!(parse_slash("/quit"), Some(SlashCommand::Quit));
        assert_eq!(parse_slash("/exit"), Some(SlashCommand::Quit));
        assert_eq!(parse_slash("/q"), Some(SlashCommand::Quit));
    }

    #[test]
    fn parse_list_and_help() {
        assert_eq!(parse_slash("/modes"), Some(SlashCommand::Modes));
        assert_eq!(parse_slash("/harnesses"), Some(SlashCommand::Harnesses));
        assert_eq!(parse_slash("/help"), Some(SlashCommand::Help));
    }

    #[test]
    fn non_slash_is_none() {
        assert_eq!(parse_slash("hello"), None);
        assert_eq!(parse_slash(""), None);
        assert_eq!(parse_slash("  mode plan"), None);
    }

    #[test]
    fn unknown_and_missing_args() {
        assert_eq!(
            parse_slash("/foo"),
            Some(SlashCommand::Unknown("foo".into()))
        );
        assert_eq!(
            parse_slash("/mode"),
            Some(SlashCommand::Unknown("mode".into()))
        );
        assert_eq!(
            parse_slash("/harness"),
            Some(SlashCommand::Unknown("harness".into()))
        );
    }
}
