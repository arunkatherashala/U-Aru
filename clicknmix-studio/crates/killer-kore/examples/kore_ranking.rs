//! KORE CLI example: load (or seed + save) a fruit-fight ranking
//! `.kore` file, print the ranking table, run a RAG search /
//! grounded answer, and score golden-query evals.
//!
//! Usage:
//!   cargo run -p killer-kore --example kore_ranking -- [ranking.kore] [query words...]
//!   cargo run -p killer-kore --example kore_ranking -- data/fruit-fight-ranking.kore banana ninja
//!   cargo run -p killer-kore --example kore_ranking -- --win "Banana Ninja" "Durian Villain"
//!
//! With no file argument it uses `fruit-fight-ranking.kore` in the
//! current directory, seeding the 17 warriors if the file is absent.

use killer_kore::{evaluate, seed_fruit_fight, GoldenQuery, KoreStore};
use std::path::PathBuf;
use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // --win "Winner" "Loser" [file] : record a Round 1 match and save.
    if args.first().map(|s| s.as_str()) == Some("--win") {
        if args.len() < 3 {
            eprintln!("usage: --win \"Winner\" \"Loser\" [ranking.kore]");
            exit(2);
        }
        let path = PathBuf::from(args.get(3).cloned()
            .unwrap_or_else(|| "fruit-fight-ranking.kore".into()));
        let mut store = load_or_seed(&path);
        let episode = store.matches.len() as u32 + 1;
        match store.record_match(episode, "Round 1", &args[1], &args[2]) {
            Ok(()) => {
                store.save(&path).expect("save .kore");
                println!("Recorded: {} beat {} (episode {}), saved {}",
                    args[1], args[2], episode, path.display());
                print_ranking(&store);
            }
            Err(e) => { eprintln!("error: {e}"); exit(1); }
        }
        return;
    }

    let (path, query) = match args.first() {
        Some(a) if a.ends_with(".kore") => (
            PathBuf::from(a),
            if args.len() > 1 { args[1..].join(" ") } else { "banana ninja".into() },
        ),
        _ => (
            PathBuf::from("fruit-fight-ranking.kore"),
            if args.is_empty() { "banana ninja".into() } else { args.join(" ") },
        ),
    };

    let store = load_or_seed(&path);
    println!("KORE store '{}' from {} : {} documents, {} warriors, {} matches",
        store.name, path.display(), store.documents.len(),
        store.warriors.len(), store.matches.len());
    print_ranking(&store);

    println!("\nSearch: \"{query}\"");
    for (i, hit) in store.search(&query, 3).iter().enumerate() {
        println!("  {}. [{}] score={:.3} bm25={:.3} vector={:.3} - {}",
            i + 1, hit.doc_id, hit.score, hit.bm25, hit.vector, hit.title);
    }
    println!("\nGrounded answer:\n{}", store.answer(&query));

    let golden = vec![
        GoldenQuery { query: "banana ninja".into(), expected_doc_id: "banana-ninja".into() },
        GoldenQuery { query: "watermelon fighter".into(), expected_doc_id: "watermelon-fighter".into() },
        GoldenQuery { query: "fruit fight rules rounds ranking".into(), expected_doc_id: "fruit-fight-rules".into() },
        GoldenQuery { query: "durian villain dark".into(), expected_doc_id: "durian-villain".into() },
    ];
    let report = evaluate(&store, &golden, 3);
    println!("\nEvals ({} golden queries @3): recall={:.2} precision={:.2} mrr={:.2}",
        report.queries, report.recall_at_k, report.precision_at_k, report.mrr);
}

fn load_or_seed(path: &PathBuf) -> KoreStore {
    if path.exists() {
        match KoreStore::load(path) {
            Ok(s) => return s,
            Err(e) => {
                eprintln!("warning: {} is not a valid .kore file ({e}); seeding fresh 17 warriors",
                    path.display());
            }
        }
    }
    let store = seed_fruit_fight();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).ok();
        }
    }
    store.save(path).expect("save seed .kore");
    println!("Seeded new .kore file: {}", path.display());
    store
}

fn print_ranking(store: &KoreStore) {
    println!("\n{:<5}{:<20}{:<10}{:<6}{:<8}{:<8}{}",
        "Rank", "Warrior", "Team", "Wins", "Losses", "Points", "Round");
    for (i, w) in store.ranking().iter().enumerate() {
        println!("{:<5}{:<20}{:<10}{:<6}{:<8}{:<8}{}",
            i + 1, w.name, w.team, w.wins, w.losses, w.points, w.round);
    }
}
