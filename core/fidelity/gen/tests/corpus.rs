use pikko_doc::{Kind, load};
use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../corpus")
}

#[test]
fn thirty_samples_ten_of_each_kind() {
    let s = pikko_fidelity_gen::build();
    assert_eq!(s.len(), 30);
    for (kind, prefix) in [
        (Kind::Doc, "doc-"),
        (Kind::Sheet, "sheet-"),
        (Kind::Deck, "deck-"),
    ] {
        let ids: Vec<_> = s
            .iter()
            .filter(|x| x.kind == kind)
            .map(|x| x.id.clone())
            .collect();
        assert_eq!(ids.len(), 10);
        assert!(ids.iter().all(|i| i.starts_with(prefix)));
    }
}

#[test]
fn every_sample_loads_back_and_validates() {
    for s in pikko_fidelity_gen::build() {
        let c = load(&s.bytes).unwrap_or_else(|e| panic!("{}: {e}", s.id));
        assert_eq!(c, s.container, "{}", s.id);
    }
}

#[test]
fn the_required_cases_are_present() {
    let s = pikko_fidelity_gen::build();
    let text = |id: &str| {
        pikko_fidelity_gen::canon_lines(&s.iter().find(|x| x.id == id).unwrap().container.body)
            .join("\n")
    };
    assert!(text("doc-08").contains("வணக்கம்"), "Tamil letter");
    assert!(text("doc-09").contains("सूचना"), "Hindi notice");
    assert!(text("sheet-08").contains("மாணவர் பெயர்"), "Tamil headers");
    assert!(text("deck-06").contains("நிகழ்ச்சி நிரல்"), "Tamil deck");
    let slides = |id: &str| match &s.iter().find(|x| x.id == id).unwrap().container.body {
        pikko_doc::Body::Deck(d) => d.slides.len(),
        _ => 0,
    };
    assert_eq!(slides("deck-07"), 40);
    assert_eq!(slides("deck-10"), 1);
    let cells = |id: &str| match &s.iter().find(|x| x.id == id).unwrap().container.body {
        pikko_doc::Body::Sheet(w) => w.sheets[0].cells.len(),
        _ => 0,
    };
    assert!(cells("sheet-09") >= 5000 * 5);
}

#[test]
fn probes_are_at_most_twenty_and_appear_in_the_text() {
    for s in pikko_fidelity_gen::build() {
        let text = pikko_fidelity_gen::canon_lines(&s.container.body).join("\n");
        let m: serde_json::Value =
            serde_json::from_str(&pikko_fidelity_gen::manifest(std::slice::from_ref(&s))).unwrap();
        let probes = m[0]["expect"]["text_probes"].as_array().unwrap();
        assert!(probes.len() <= 20, "{}", s.id);
        assert!(!probes.is_empty(), "{}", s.id);
        for p in probes {
            assert!(text.contains(p.as_str().unwrap()), "{}: {p}", s.id);
        }
    }
}

#[test]
fn committed_corpus_matches_the_generator() {
    let dir = corpus_dir();
    let samples = pikko_fidelity_gen::build();
    for s in &samples {
        let on_disk =
            std::fs::read(dir.join(&s.file)).unwrap_or_else(|_| panic!("missing {}", s.file));
        assert_eq!(
            on_disk, s.bytes,
            "{} is stale: run cargo run -p pikko-fidelity-gen -- core/fidelity/corpus",
            s.file
        );
    }
    let manifest = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
    assert_eq!(manifest, pikko_fidelity_gen::manifest(&samples));
}
