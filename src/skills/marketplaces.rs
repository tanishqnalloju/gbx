//! Known official skill / plugin marketplaces (URLs for humans + future fetch).

#[derive(Debug, Clone)]
pub struct Marketplace {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub notes: &'static str,
}

pub fn known_marketplaces() -> Vec<Marketplace> {
    vec![
        Marketplace {
            id: "codex",
            name: "Codex / OpenAI plugins",
            url: "https://github.com/openai/codex",
            notes: "Codex skills under `.agents/skills`; plugins + marketplace.json in Codex plugin ecosystem. Also see OpenAI Codex plugin docs.",
        },
        Marketplace {
            id: "claude",
            name: "claude-plugins-official / Anthropic community",
            url: "https://github.com/anthropics/claude-plugins-official",
            notes: "Official Claude Code plugins; community skills under `.claude/skills` and `.claude-plugin/plugin.json`.",
        },
        Marketplace {
            id: "claude-community",
            name: "Anthropic skills / agent skills",
            url: "https://github.com/anthropics/skills",
            notes: "Canonical agentskills SKILL.md examples from Anthropic.",
        },
        Marketplace {
            id: "grok",
            name: "xAI plugin marketplace",
            url: "https://github.com/xai-org/plugin-marketplace",
            notes: "Grok Build / Grok CLI plugins; skills under `.grok/skills`, marketplace at `.grok-plugin/marketplace.json`.",
        },
        Marketplace {
            id: "cursor",
            name: "Cursor marketplace (publish docs)",
            url: "https://docs.cursor.com/context/rules-skills",
            notes: "Cursor skills / rules; plugin layout under `.cursor/skills` and `.cursor-plugin/`. Publish via Cursor marketplace docs.",
        },
        Marketplace {
            id: "agentskills",
            name: "Agent Skills spec",
            url: "https://agentskills.io",
            notes: "Canonical SKILL.md frontmatter + body format used as gbx normalized import target.",
        },
    ]
}

pub fn print_marketplaces() {
    println!("Known skill / plugin marketplaces");
    println!();
    for m in known_marketplaces() {
        println!("  [{}] {}", m.id, m.name);
        println!("      URL:   {}", m.url);
        println!("      Notes: {}", m.notes);
        println!();
    }
    println!("Remote install is stubbed. Clone locally, then:");
    println!("  gbx skills import <path> [--trust]");
}
