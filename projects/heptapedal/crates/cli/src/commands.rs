//! Command dispatch and handlers — the behaviour behind each subcommand.

use uuid::Uuid;

use hepta_core::{
    PgPool, embedder::TeiEmbedder, link, prompt, search, search::EntryKind, story, user,
};

use crate::cli::{Cmd, PromptCmd, StoryCmd};
use crate::output::{first_line, format_tags, print_prompt, print_search_pretty, print_story};

/// Run a parsed command.
pub async fn run(
    cmd: Cmd,
    pool: &PgPool,
    embedder: &TeiEmbedder,
    user_id: Uuid,
) -> anyhow::Result<()> {
    match cmd {
        Cmd::Init { email } => {
            user::ensure_user(pool, user_id, &email).await?;
            println!("Initialized user {user_id} ({email})");
        }
        Cmd::Prompt { action } => run_prompt(action, pool, embedder, user_id).await?,
        Cmd::Story { action } => run_story(action, pool, embedder, user_id).await?,
        Cmd::Link {
            prompt_id,
            story_id,
            notes,
        } => {
            let ok = link::link(pool, user_id, prompt_id, story_id, notes.as_deref()).await?;
            if ok {
                println!("Linked prompt {prompt_id} ↔ story {story_id}");
            } else {
                eprintln!(
                    "Link not created — one of these is not yours: prompt {prompt_id}, story {story_id}"
                );
                std::process::exit(1);
            }
        }
        Cmd::Unlink {
            prompt_id,
            story_id,
        } => {
            if link::unlink(pool, user_id, prompt_id, story_id).await? {
                println!("Unlinked prompt {prompt_id} ↔ story {story_id}");
            } else {
                eprintln!("No matching link found");
                std::process::exit(1);
            }
        }
        Cmd::Search {
            query,
            limit,
            tags,
            language,
            min_score,
            kinds,
            json,
        } => {
            let kinds: Vec<EntryKind> = kinds.into_iter().map(EntryKind::from).collect();
            let result = search::search(
                pool,
                embedder,
                user_id,
                &query,
                limit,
                &tags,
                language.as_deref(),
                min_score,
                &kinds,
            )
            .await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                print_search_pretty(&result);
            }
        }
    }
    Ok(())
}

async fn run_prompt(
    action: PromptCmd,
    pool: &PgPool,
    embedder: &TeiEmbedder,
    user_id: Uuid,
) -> anyhow::Result<()> {
    match action {
        PromptCmd::Add {
            text,
            language,
            tags,
        } => {
            let id = prompt::add_prompt(pool, embedder, user_id, &text, &language, &tags).await?;
            println!("Added prompt {id}");
        }
        PromptCmd::Get { id, json } => match prompt::get_prompt(pool, user_id, id).await? {
            Some(p) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&p)?);
                } else {
                    print_prompt(&p);
                }
            }
            None => {
                eprintln!("No prompt found for id {id}");
                std::process::exit(1);
            }
        },
        PromptCmd::Update {
            id,
            text,
            language,
            tag,
            clear_tags,
            json,
        } => {
            let tags = resolve_tags(tag, clear_tags);
            let fields = prompt::UpdateFields {
                text,
                language,
                tags,
            };
            match prompt::update_prompt(pool, embedder, user_id, id, fields).await? {
                Some(p) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&p)?);
                    } else {
                        println!("Updated prompt {}", p.id);
                        print_prompt(&p);
                    }
                }
                None => {
                    eprintln!("No prompt found for id {id}");
                    std::process::exit(1);
                }
            }
        }
        PromptCmd::Delete { id } => {
            if prompt::delete_prompt(pool, user_id, id).await? {
                println!("Deleted prompt {id}");
            } else {
                eprintln!("No prompt found for id {id}");
                std::process::exit(1);
            }
        }
        PromptCmd::List { limit, json } => {
            let entries = prompt::list_prompts(pool, user_id, limit).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&entries)?);
            } else {
                for p in &entries {
                    println!(
                        "{}  ({}){}  {}",
                        p.id,
                        p.language,
                        format_tags(&p.tags),
                        p.text
                    );
                }
            }
        }
        PromptCmd::Links { id, json } => {
            match link::list_stories_for_prompt(pool, user_id, id).await? {
                Some(links) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&links)?);
                    } else if links.is_empty() {
                        println!("No stories linked to prompt {id}");
                    } else {
                        for l in &links {
                            let notes = l
                                .notes
                                .as_deref()
                                .map(|n| format!("  // {n}"))
                                .unwrap_or_default();
                            println!("story {}{}", l.story_id, notes);
                        }
                    }
                }
                None => {
                    eprintln!("No prompt found for id {id}");
                    std::process::exit(1);
                }
            }
        }
    }
    Ok(())
}

async fn run_story(
    action: StoryCmd,
    pool: &PgPool,
    embedder: &TeiEmbedder,
    user_id: Uuid,
) -> anyhow::Result<()> {
    match action {
        StoryCmd::Add {
            text,
            language,
            tags,
        } => {
            let id = story::add_story(pool, embedder, user_id, &text, &language, &tags).await?;
            println!("Added story {id}");
        }
        StoryCmd::Get { id, json } => match story::get_story(pool, user_id, id).await? {
            Some(s) => {
                if json {
                    println!("{}", serde_json::to_string_pretty(&s)?);
                } else {
                    print_story(&s);
                }
            }
            None => {
                eprintln!("No story found for id {id}");
                std::process::exit(1);
            }
        },
        StoryCmd::Update {
            id,
            text,
            language,
            tag,
            clear_tags,
            json,
        } => {
            let tags = resolve_tags(tag, clear_tags);
            let fields = story::UpdateFields {
                text,
                language,
                tags,
            };
            match story::update_story(pool, embedder, user_id, id, fields).await? {
                Some(s) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&s)?);
                    } else {
                        println!("Updated story {}", s.id);
                        print_story(&s);
                    }
                }
                None => {
                    eprintln!("No story found for id {id}");
                    std::process::exit(1);
                }
            }
        }
        StoryCmd::Delete { id } => {
            if story::delete_story(pool, user_id, id).await? {
                println!("Deleted story {id}");
            } else {
                eprintln!("No story found for id {id}");
                std::process::exit(1);
            }
        }
        StoryCmd::List { limit, json } => {
            let entries = story::list_stories(pool, user_id, limit).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&entries)?);
            } else {
                for s in &entries {
                    println!(
                        "{}  ({}){}  {}",
                        s.id,
                        s.language,
                        format_tags(&s.tags),
                        first_line(&s.text)
                    );
                }
            }
        }
        StoryCmd::Links { id, json } => {
            match link::list_prompts_for_story(pool, user_id, id).await? {
                Some(links) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&links)?);
                    } else if links.is_empty() {
                        println!("No prompts linked to story {id}");
                    } else {
                        for l in &links {
                            let notes = l
                                .notes
                                .as_deref()
                                .map(|n| format!("  // {n}"))
                                .unwrap_or_default();
                            println!("prompt {}{}", l.prompt_id, notes);
                        }
                    }
                }
                None => {
                    eprintln!("No story found for id {id}");
                    std::process::exit(1);
                }
            }
        }
    }
    Ok(())
}

/// `None` = leave alone, `Some(vec![])` = clear, `Some([...])` = replace.
/// Clap's `conflicts_with` already guarantees `--tag` and `--clear-tags`
/// aren't both set.
fn resolve_tags(tag: Vec<String>, clear_tags: bool) -> Option<Vec<String>> {
    if clear_tags {
        Some(Vec::new())
    } else if tag.is_empty() {
        None
    } else {
        Some(tag)
    }
}
