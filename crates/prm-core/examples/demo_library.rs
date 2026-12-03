//! Builds the made-up libraries the tutorial videos start from (OpenStage Studio's demo stages), through the library's own
//! code, so each one is what a person would have after doing the same steps in the window.
//!
//!   cargo run -p prm-core --example demo_library -- <demo files folder> <library folder> <variant>
//!
//! The demo files folder holds bib/ and pdf/ (made by the course's tools/make-files.mjs). Variants:
//!
//! * `starter`   "My Library" with one project and no sources yet;
//! * `imported`  the starter library with the teaching list (18 sources) imported into the project;
//! * `teaching`  "Teaching Library": two projects, about 30 sources, collections, labels, ratings, PDFs, notes, one source in the trash;
//! * `nopdf`     the teaching library without its PDFs;
//! * `copies`    the teaching library with a citation copied that has since changed;
//! * `backup:<zip>` with any variant: also writes a backup of the library to <zip>.
//!
//! All names, sources and text are invented.

use prm_core::library::{CiteRequest, Library};
use prm_core::model::*;
use std::path::{Path, PathBuf};

type R<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> R<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: demo_library <demo files folder> <library folder> <variant>[,backup:<zip>]");
        std::process::exit(2);
    }
    let files = PathBuf::from(&args[0]);
    let root = PathBuf::from(&args[1]);
    let mut variant = String::new();
    let mut backup_to: Option<PathBuf> = None;
    for part in args[2..].iter().flat_map(|a| a.split(',')) {
        if let Some(z) = part.strip_prefix("backup:") {
            backup_to = Some(PathBuf::from(z));
        } else {
            variant = part.to_string();
        }
    }
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    let mut lib = Library::open(&root, "demo-builder", "demo-builder")?;
    let result = build(&mut lib, &files, &variant);
    if result.is_ok() {
        if let Some(z) = &backup_to {
            if let Some(dir) = z.parent() {
                std::fs::create_dir_all(dir)?;
            }
            prm_core::backup::backup(&lib, z, true)?;
        }
    }
    let info = lib.info();
    lib.close();
    result?;
    let info = info?;
    println!("{} ({}): {:?}", info.name, variant, info.counts);
    Ok(())
}

/// With a fixed clock (PRM_FIXED_CLOCK), moves it on a minute, so each step has its own time (and its own snapshot name).
fn tick() {
    let var = prm_core::util::FIXED_CLOCK_VAR;
    if let Some(t) = std::env::var(var).ok().and_then(|v| chrono::DateTime::parse_from_rfc3339(&v).ok()) {
        let next = t + chrono::Duration::minutes(1);
        std::env::set_var(var, next.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    }
}

fn read(files: &Path, name: &str) -> R<String> {
    Ok(std::fs::read_to_string(files.join("bib").join(name))?)
}

/// Import one file into a project, accepting every record (a duplicate too, when `keep_duplicates`).
fn import(lib: &mut Library, files: &Path, name: &str, project_id: &str, keep_duplicates: bool) -> R<()> {
    tick();
    let text = read(files, name)?;
    let batch = lib.stage_import(name, &text, "", "", project_id, "", None)?;
    if keep_duplicates {
        for r in &batch.records {
            if r.decision != "accept" && r.status != "error" {
                lib.set_staged(&batch.id, r.index, Some("accept"), None)?;
            }
        }
    }
    lib.commit_import(&batch.id)?;
    Ok(())
}

fn all_refs(lib: &Library) -> R<Vec<Reference>> {
    Ok(lib.store.all::<Reference>()?.into_iter().filter(|r| r.trashed_at.is_none()).collect())
}

fn title_of(r: &Reference) -> String {
    r.fields.get("title").map(|v| v.to_string()).unwrap_or_default()
}

/// The id of the source whose title starts with `start` (the first one, by title then id, when two do).
fn id(lib: &Library, start: &str) -> R<String> {
    let all = all_refs(lib)?;
    let exact: Vec<Reference> = all.iter().filter(|r| title_of(r) == start).cloned().collect();
    let mut v: Vec<Reference> = if exact.is_empty() { all.into_iter().filter(|r| title_of(r).starts_with(start)).collect() } else { exact };
    v.sort_by(|a, b| a.created.cmp(&b.created).then(a.id.cmp(&b.id)));
    v.first().map(|r| r.id.clone()).ok_or_else(|| format!("no source titled {start}").into())
}

fn ids(lib: &Library, starts: &[&str]) -> R<Vec<String>> {
    starts.iter().map(|s| id(lib, s)).collect()
}

fn build(lib: &mut Library, files: &Path, variant: &str) -> R<()> {
    match variant {
        "starter" | "imported" => {
            lib.rename("My Library")?;
            let p = lib.create_project("Feedback in online courses", "apa-7", Some("Timing of feedback in short courses"))?;
            if variant == "imported" {
                import(lib, files, "teaching-sources.ris", &p.id, false)?;
            }
            Ok(())
        }
        "teaching" | "nopdf" | "copies" => teaching(lib, files, variant),
        v => Err(format!("unknown variant {v}").into()),
    }
}

fn teaching(lib: &mut Library, files: &Path, variant: &str) -> R<()> {
    lib.rename("Teaching Library")?;
    let p1 = lib.create_project("Feedback in online courses", "apa-7", Some("Timing of feedback in short courses"))?;
    let p2 = lib.create_project("Study habits review", "apa-7", Some("Weekly practice and study habits"))?;
    import(lib, files, "teaching-sources.ris", &p1.id, false)?;
    // The second list holds a second copy of the Marlow and Quill article; it is kept, to be found and merged later.
    import(lib, files, "methods-sources.bib", &p2.id, true)?;
    import(lib, files, "extra-sources.json", "", false)?;

    tick();
    // The study habits project's own sources.
    let habits = ids(lib, &["How weekly quizzes", "Spacing practice", "Reading before class", "Note-taking by hand", "Self-testing and confidence", "The Study Habits Notebook", "Planning study time"])?;
    lib.add_to_project(&p2.id, &habits)?;

    tick();
    // Collections.
    let feedback = ids(lib, &["Feedback timing in short online courses", "Peer comments", "What learners say", "Designing Feedback", "Working with comments", "A guide to writing useful comments", "Audio comments"])?;
    lib.save_collection(Collection { name: "Feedback".into(), ref_ids: feedback, ..Default::default() })?;
    lib.save_collection(Collection { name: "Study habits".into(), ref_ids: habits.clone(), ..Default::default() })?;
    let methods = ids(lib, &["Rubrics and the clarity", "Short deadlines", "Learner survey results", "Course feedback survey data"])?;
    lib.save_collection(Collection { name: "Methods and data".into(), ref_ids: methods, ..Default::default() })?;

    tick();
    // Labels and ratings.
    lib.create_labels(&[("To read".into(), "#3B82F6".into()), ("Key source".into(), "#F59E0B".into())])?;
    let labels: Vec<Label> = lib.store.all()?;
    let label = |name: &str| labels.iter().find(|l| l.name == name).map(|l| l.id.clone()).unwrap_or_default();
    lib.set_labels(&ids(lib, &["Feedback timing in short online courses", "How weekly quizzes"])?, &label("Key source"), true)?;
    lib.set_labels(&ids(lib, &["Rubrics and the clarity", "Short courses and long habits", "Learner choice and effort"])?, &label("To read"), true)?;
    lib.set_rating(&ids(lib, &["Feedback timing in short online courses"])?, 5)?;
    lib.set_rating(&ids(lib, &["Peer comments", "How weekly quizzes"])?, 4)?;
    lib.set_rating(&ids(lib, &["What learners say"])?, 3)?;

    tick();
    // PDFs.
    if variant != "nopdf" {
        let pdfs = [
            ("Feedback timing in short online courses", "Marlow-Quill-2024-feedback-timing.pdf"),
            ("How weekly quizzes", "Veltman-2023-weekly-quizzes.pdf"),
            ("Peer comments", "Ashgrove-2022-peer-comments.pdf"),
            ("Spacing practice", "Pimentel-Roe-2021-spacing.pdf"),
            ("What learners say", "Kessendorf-2020-video-feedback.pdf"),
        ];
        for (title, file) in pdfs {
            let rid = id(lib, title)?;
            lib.attach_file(&rid, &files.join("pdf").join(file), "managed", "full-text")?;
        }
    }

    tick();
    // Notes in the feedback project.
    let marlow = id(lib, "Feedback timing in short online courses")?;
    let kessendorf = id(lib, "What learners say")?;
    let ashgrove = id(lib, "Peer comments")?;
    let note = |kind: &str, title: &str, body: &str, r: &str, page: &str| Note {
        kind: kind.into(),
        project_id: p1.id.clone(),
        title: title.into(),
        body: body.into(),
        ref_ids: vec![r.to_string()],
        locator_label: "page".into(),
        locator: page.into(),
        anchor_state: "resolved".into(),
        ..Default::default()
    };
    lib.save_note(note("paraphrase", "Comments read within two days", "Most learners read comments on their work within two days of getting them back.", &marlow, "104"))?;
    lib.save_note(note("summary", "Video comments feel personal", "Learners describe short video comments as more personal than written ones.", &kessendorf, "61"))?;
    lib.save_note(note("question", "Does timing matter for peer comments too?", "Check whether the timing effect holds when the comments come from other learners.", &ashgrove, "12"))?;

    // The feedback manuscript's sources.
    lib.set_manuscript_use(&p1.active_manuscript, &[marlow.clone(), kessendorf.clone(), ashgrove.clone()], UseState::Candidate)?;

    tick();
    // One source already in the trash.
    lib.trash(&ids(lib, &["Tips for returning to study"])?)?;

    tick();
    if variant == "copies" {
        // A citation copied for the study habits manuscript, which changes once a second Veltman 2023 paper joins it.
        let veltman = id(lib, "How weekly quizzes")?;
        let req = CiteRequest {
            manuscript_id: p2.active_manuscript.clone(),
            items: vec![CiteItem { ref_id: veltman.clone(), ..Default::default() }],
            mode: OutputMode::Parenthetical,
            ..Default::default()
        };
        let out = lib.render(&req)?;
        lib.record_copy(&req, &out)?;
        lib.set_manuscript_use(&p2.active_manuscript, &[veltman], UseState::Copied)?;
        let mut r = Reference { rtype: "article-journal".into(), ..Default::default() };
        r.creators.push(Creator { role: "author".into(), name: Name::person("Veltman", "Pieter") });
        r.issued = Some(PartialDate::year(2023));
        for (k, v) in [("title", "Quiz anxiety and weekly practice"), ("container_title", "Review of Study Skills Research"), ("volume", "8"), ("issue", "4"), ("page", "120-139"), ("doi", "10.5555/rssr.2023.0120")] {
            r.fields.insert(k.into(), v.into());
        }
        let second = lib.add_reference(r, Some(&p2.id))?.id;
        lib.set_manuscript_use(&p2.active_manuscript, &[second], UseState::Candidate)?;
    }
    Ok(())
}
