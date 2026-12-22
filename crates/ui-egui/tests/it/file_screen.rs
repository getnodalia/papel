//! The File screen: the start pages with their navigation, and Info, Save As and Export over an
//! open document.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use papel_ui_egui::{Dialog, FilePage, PapelApp};

const PDF: &[u8] = include_bytes!("../data/form.pdf");

fn harness(documents: &[&str]) -> Harness<'static, PapelApp> {
    let documents: Vec<String> = documents.iter().map(ToString::to_string).collect();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |_cc| {
        let mut app = PapelApp::new();
        app.set_option("language", "en").unwrap();
        for name in &documents {
            app.open_bytes(name, None, PDF.to_vec()).unwrap();
        }
        app
    });
    h.run_steps(5);
    h
}

/// A row of the navigation, which is the left column of the window.
fn nav<'h>(h: &'h Harness<'static, PapelApp>, label: &'h str) -> Option<egui_kittest::Node<'h>> {
    h.query_all_by_label(label).find(|n| n.rect().left() < 60.0 && n.rect().top() > 90.0)
}

fn pick(h: &mut Harness<'static, PapelApp>, label: &str) {
    nav(h, label).unwrap_or_else(|| panic!("{label} is in the navigation")).click();
    h.run_steps(3);
}

#[test]
fn with_nothing_open_only_the_start_pages_are_offered() {
    let mut h = harness(&[]);
    assert_eq!(h.state().file_page(), Some(FilePage::Home));
    for label in ["Home", "New", "Open", "About", "Preferences"] {
        assert!(nav(&h, label).is_some(), "{label}");
    }
    for label in ["Back", "Info", "Save", "Save As", "Print", "Export", "Close"] {
        assert!(nav(&h, label).is_none(), "{label} needs a document");
    }
    assert!(!h.state_mut().open_file_page(FilePage::Info), "and Info is refused");
    pick(&mut h, "New");
    assert_eq!(h.state().file_page(), Some(FilePage::New));
    h.get_by_label("New blank PDF").click();
    h.run_steps(3);
    assert!(h.state().active.is_some(), "the blank document shows");
    assert_eq!(h.state().file_page(), None);
}

#[test]
fn with_nothing_open_home_takes_the_place_of_back() {
    let start = harness(&[]);
    let mut over_document = harness(&["one.pdf"]);
    assert!(over_document.state_mut().open_file_page(FilePage::Home));
    over_document.run_steps(3);
    let top = |h: &Harness<'static, PapelApp>, label: &str| nav(h, label).map(|n| n.rect().top());
    assert!(top(&over_document, "Back").is_some());
    assert_eq!(top(&start, "Home"), top(&over_document, "Back"), "no empty row above Home");
}

#[test]
fn back_and_escape_return_to_the_document_home_was_opened_from() {
    let mut h = harness(&["one.pdf", "two.pdf", "three.pdf"]);
    h.state_mut().active = Some(1);
    h.run_steps(2);
    h.get_by_label("Home").click();
    h.run_steps(3);
    assert_eq!((h.state().active, h.state().file_page()), (None, Some(FilePage::Home)));
    pick(&mut h, "Back");
    assert_eq!((h.state().active, h.state().file_page()), (Some(1), None));
    h.get_by_label("Home").click();
    h.run_steps(3);
    pick(&mut h, "Open");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().active, Some(1));
}

#[test]
fn escape_closes_a_dialog_over_the_file_screen_and_not_the_screen() {
    let mut h = harness(&["one.pdf"]);
    assert!(h.state_mut().open_file_page(FilePage::Info));
    h.run_steps(3);
    pick(&mut h, "Preferences");
    assert_eq!(h.state().dialog, Some(Dialog::Preferences));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!((h.state().dialog, h.state().file_page()), (None, Some(FilePage::Info)));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().file_page(), None);
}

#[test]
fn document_pages_are_about_the_tab_they_opened_over() {
    let mut h = harness(&["one.pdf", "two.pdf"]);
    h.state_mut().active = Some(0);
    h.run_steps(2);
    h.get_by_label("Home").click();
    h.run_steps(3);
    pick(&mut h, "Info");
    assert_eq!((h.state().active, h.state().file_page()), (Some(0), Some(FilePage::Info)));
    h.get_by_label_contains("one.pdf: 1 page");
    h.get_by_label("PDF version");
    // Another tab coming to the front shows its document, not File over it.
    h.get_by_label("two.pdf").click();
    h.run_steps(3);
    assert_eq!((h.state().active, h.state().file_page()), (Some(1), None));
}

#[test]
fn a_card_runs_its_command_on_the_document() {
    let mut h = harness(&["one.pdf"]);
    assert!(h.state_mut().open_file_page(FilePage::Info));
    h.run_steps(3);
    h.get_by_label("Protect using password").click();
    h.run_steps(3);
    assert_eq!(h.state().dialog, Some(Dialog::Protect));
}

#[test]
fn a_workspace_or_a_tool_puts_the_file_page_away() {
    let mut h = harness(&["one.pdf"]);
    assert!(h.state_mut().open_file_page(FilePage::Export));
    h.run_steps(3);
    h.get_by_label("Export to Word");
    h.get_by_label("Convert").click();
    h.run_steps(3);
    assert_eq!((h.state().active, h.state().file_page()), (Some(0), None));
    assert!(h.state().left_open, "and its tools show");
}

#[test]
fn a_tool_opened_from_home_takes_the_navigations_place_until_it_closes() {
    let mut h = harness(&[]);
    h.get_by_label("Prepare a form").click();
    h.run_steps(4);
    assert_eq!(h.state().file_page(), Some(FilePage::Home), "Home stays beside the tool");
    assert!(nav(&h, "New").is_none());
    h.state_mut().left_open = false;
    h.run_steps(3);
    assert!(nav(&h, "New").is_some());
}

#[test]
fn keys_do_not_reach_the_pages_under_a_file_page() {
    let mut h = harness(&["one.pdf"]);
    let pages = h.state().session.docs()[0].info.pages.len();
    let zoom = h.state().views[0].zoom;
    assert!(h.state_mut().open_file_page(FilePage::Export));
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Plus);
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(h.state().session.docs()[0].info.pages.len(), pages);
    assert_eq!(h.state().views[0].zoom, zoom);
    assert_eq!(h.state().file_page(), Some(FilePage::Export));
}
