//! Human-readable (`--json`-off) rendering for the CLI.

use hepta_core::{prompt, search, story};

pub fn format_tags(tags: &[String]) -> String {
    if tags.is_empty() {
        String::new()
    } else {
        format!("  [{}]", tags.join(", "))
    }
}

pub fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

pub fn print_prompt(p: &prompt::Prompt) {
    println!("{}  ({}){}", p.id, p.language, format_tags(&p.tags));
    println!("text: {}", p.text);
    println!("updated_at: {}", p.updated_at);
}

pub fn print_story(s: &story::Story) {
    println!("{}  ({}){}", s.id, s.language, format_tags(&s.tags));
    for line in s.text.lines() {
        println!("  {line}");
    }
    println!("updated_at: {}", s.updated_at);
}

pub fn print_search_pretty(result: &search::SearchResult) {
    if result.results.is_empty() {
        println!("No results for {:?} (model={})", result.query, result.model);
        return;
    }
    for hit in &result.results {
        println!(
            "[{:.2}] ({}, {}){}  {}",
            hit.score,
            hit.kind,
            hit.language,
            format_tags(&hit.tags),
            first_line(&hit.text)
        );
        for line in hit.text.lines().skip(1) {
            println!("       {line}");
        }
        println!();
    }
}
