//! Known plugin marketplaces (Cursor / Claude / Codex) — notes for humans; HTTP install deferred.

use crate::skills::marketplaces::{known_marketplaces, Marketplace};

pub fn plugin_marketplaces() -> Vec<Marketplace> {
    let mut out = known_marketplaces();
    // Prefer Cursor plugins repo as the primary pack source for this slice.
    out.insert(
        0,
        Marketplace {
            id: "cursor-plugins",
            name: "Cursor plugins (official monorepo)",
            url: "https://github.com/cursor/plugins",
            notes: "Real packs (pstack, shadcn, github, …) ship with `.cursor-plugin/plugin.json` + `skills/`. Clone or use a local Cursor cache, then: gbx plugins import <path> [--trust].",
        },
    );
    out
}

pub fn print_marketplaces() {
    println!("Known plugin / skill marketplaces");
    println!();
    for m in plugin_marketplaces() {
        println!("  [{}] {}", m.id, m.name);
        println!("      URL:   {}", m.url);
        println!("      Notes: {}", m.notes);
        println!();
    }
    println!("Remote HTTP install is stubbed. Clone or point at a local Cursor plugin cache, then:");
    println!("  gbx plugins import <path> [--trust]");
    println!("Example (box Cursor cache):");
    println!("  gbx plugins import /home/box/agent-data/plugins/cache/cursor-public/pstack/<hash>");
}
