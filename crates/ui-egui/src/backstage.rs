//! The File screen: the start screen, and File over an open document. It is the File view the
//! Nodalia office apps share (`nodalia_theme::office`): a navigation island beside a page island,
//! so Papel's Home, New, Open, Info, Save As and Export read like Letra's, Celdas's and Lámina's.
//!
//! Home, New and Open are the start pages: they show while no tab is at the front. Info, Save As
//! and Export are about a document, so they show over its tab. Save, Print and Close act at once.
//! Every action runs a registered command; the state here is UI-only and never saved.

use nodalia_theme::office::{self, Entry, Look, Nav};
use nodalia_theme::office_file::{self, Action, ButtonKind};
use papel_engine::DocId;

use crate::theme::{self, Tokens};
use crate::{Dialog, PapelApp, icons, panels::human_size};

/// A page of the File screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    New,
    Open,
    Info,
    SaveAs,
    Export,
}

impl Page {
    const ALL: [Page; 6] = [Page::Home, Page::New, Page::Open, Page::Info, Page::SaveAs, Page::Export];

    /// The id the navigation and `set_option("file", …)` use.
    pub fn id(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::New => "new",
            Page::Open => "open",
            Page::Info => "info",
            Page::SaveAs => "save-as",
            Page::Export => "export",
        }
    }

    pub fn parse(id: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Whether the page is about a document, so it shows over one.
    fn needs_document(self) -> bool {
        matches!(self, Page::Info | Page::SaveAs | Page::Export)
    }
}

/// What the File screen shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileScreen {
    /// The start page showing while no tab is at the front.
    start: Page,
    /// A page over the document at the front, and the tab it opened over: another tab coming to
    /// the front puts it away.
    over: Option<(Page, (Option<DocId>, bool))>,
    /// The tab last at the front (its [`crate::DocView::view_key`]), which Back returns to and
    /// the document entries act on.
    back: Option<u64>,
    /// A tool was opened from the start screen: its panel takes the navigation's place.
    tools: bool,
}

impl FileScreen {
    /// A tool panel opens: it needs the document, or the navigation's place on the start screen.
    pub(crate) fn make_room_for_tools(&mut self) {
        self.over = None;
        self.tools = true;
    }
}

impl PapelApp {
    /// The page the File screen shows, if it shows.
    pub fn file_page(&self) -> Option<Page> {
        match (self.active, self.file.over) {
            (Some(_), over) => over.map(|(page, _)| page),
            (None, _) if self.combine_showing() => None,
            (None, _) => Some(self.file.start),
        }
    }

    /// Whether a File page covers the document at the front.
    pub(crate) fn file_over_document(&self) -> bool {
        self.active.is_some() && self.file.over.is_some()
    }

    /// Whether the whole File screen shows, navigation included, in place of the side panels.
    pub(crate) fn file_screen_showing(&self) -> bool {
        self.file_page().is_some() && (self.active.is_some() || !(self.all_tools_full || self.file.tools && self.left_open))
    }

    /// Follow what came to the front since the last frame.
    pub(crate) fn sync_file_screen(&mut self) {
        let front = self.shown_tab();
        if self.file.over.is_some_and(|(_, tab)| tab != front) {
            self.file.over = None;
        }
        if let Some(view) = self.active.and_then(|i| self.views.get(i)) {
            self.file.back = Some(view.view_key());
            self.file.start = Page::Home;
            self.file.tools = false;
        }
    }

    /// The tab the document entries are about: the one at the front, or the last that was.
    fn file_document(&self) -> Option<usize> {
        self.active.or_else(|| {
            let last = self.file.back.and_then(|key| self.views.iter().position(|v| v.view_key() == key));
            last.or_else(|| self.views.len().checked_sub(1))
        })
    }

    /// Show a page of the File screen. A page about a document is refused with none open.
    pub fn open_file_page(&mut self, page: Page) -> bool {
        if page.needs_document() {
            let Some(index) = self.file_document() else { return false };
            self.active = Some(index);
            self.combine_tab.focused = false;
            self.file.over = Some((page, self.shown_tab()));
        } else {
            // Remembered here too: a tab can come and go between two frames.
            if let Some(view) = self.active.and_then(|i| self.views.get(i)) {
                self.file.back = Some(view.view_key());
            }
            self.active = None;
            self.combine_tab.focused = false;
            self.file.over = None;
            self.file.start = page;
            self.file.tools = false;
        }
        self.all_tools_full = false;
        true
    }

    /// Leave the File screen for the document it was opened from.
    fn leave_file_screen(&mut self) {
        self.active = self.file_document();
        self.file.over = None;
    }
}

/// The colours and fonts the shared office pieces draw with.
fn look(ui: &egui::Ui) -> Look {
    let t = Tokens::get(ui.ctx());
    Look::new(theme::palette(t.kind)).with_bold(theme::semibold(14.0).family)
}

/// A command's name as a page's button or card says it: without the menu's "…".
fn command_name(id: &str) -> &'static str {
    papel_engine::commands::command(id).map_or("", |c| tl!(c.label)).trim_end_matches('…')
}

/// Draw the File screen in place of the side panels and the page area.
pub(crate) fn show(app: &mut PapelApp, ui: &mut egui::Ui) {
    let Some(page) = app.file_page() else { return };
    let look = look(ui);
    let document = app.file_document();
    let mut top = vec![Entry::item("home", tl!("Home"), "home"), Entry::item("new", tl!("New"), "new"), Entry::item("open", tl!("Open"), "open")];
    if document.is_some() {
        top.extend([
            Entry::Separator,
            Entry::item("info", tl!("Info"), "info"),
            Entry::item("save", tl!("Save"), "save"),
            Entry::item("save-as", tl!("Save As"), "save-as"),
            Entry::item("print", tl!("Print"), "print"),
            Entry::item("export", tl!("Export"), "export"),
            Entry::item("close", tl!("Close"), "close"),
        ]);
    }
    let nav = Nav {
        back: if document.is_some() { tl!("Back") } else { "" },
        top,
        bottom: vec![Entry::item("about", tl!("About"), "help"), Entry::item("preferences", tl!("Preferences"), "settings")],
        selected: Some(page.id()),
    };
    let picked = office::file_view(ui, &look, &nav, |ui| page_body(app, ui, page));
    // Escape goes back to the document, unless a dialog, a menu or a field over the page owns it.
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape))
        && !app.modal_open()
        && !app.palette_open
        && !egui::Popup::is_any_open(ui.ctx())
        && !nodalia_menu::bar::is_open(ui.ctx())
        && !ui.ctx().text_edit_focused();
    match picked.as_deref() {
        Some(office::BACK) => app.leave_file_screen(),
        Some("about") => app.dialog = Some(Dialog::About),
        Some("preferences") => app.dialog = Some(Dialog::Preferences),
        // On the document itself: a save that needs a name, or a print dialog, opens over it.
        Some("save") => run_on_document(app, "file.save"),
        Some("print") => run_on_document(app, "print.dialog"),
        Some("close") => run_on_document(app, "file.close"),
        Some(id) => {
            if let Some(page) = Page::parse(id) {
                app.open_file_page(page);
            }
        }
        None if escape && document.is_some() => app.leave_file_screen(),
        None => {}
    }
}

fn run_on_document(app: &mut PapelApp, command: &str) {
    app.leave_file_screen();
    app.run_command(command);
}

/// The page itself, without the navigation: what the page island holds, also beside a tool's panel.
fn page_body(app: &mut PapelApp, ui: &mut egui::Ui, page: Page) {
    match page {
        Page::Home => {
            office::wide(ui);
            crate::home::body(app, ui);
        }
        Page::New => {
            office::wide(ui);
            new_page(app, ui);
        }
        Page::Open => open_page(app, ui),
        Page::Info => info_page(app, ui),
        Page::SaveAs => {
            let cards = [
                ("file.save_as", "save-as", "PDF"),
                ("optimize.reduce", "fullscreen-exit", ""),
                ("standards.pdfa", "file-text", "ISO 19005"),
                ("protect.password", "lock", ""),
            ];
            let look = look(ui);
            office::page(ui, &look, tl!("Save As"), |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                nodalia_cloud_ui::copies::save_copy(ui, "papel", crate::i18n::current().code(), "pdf", |_| app.cloud_pdf_copy());
                command_page(app, ui, &cards);
            });
        }
        Page::Export => {
            let cards = [
                ("export.docx", "file-text", ".docx"),
                ("export.pptx", "presentation", ".pptx"),
                ("export.rtf", "file-text", ".rtf"),
                ("export.html", "code", ".html"),
                ("export.text", "type", ".txt"),
                ("export.image", "image", "PNG · JPEG · TIFF"),
                ("export.all_images", "image", "PNG · JPEG"),
            ];
            let look = look(ui);
            office::page(ui, &look, tl!("Export"), |ui| command_page(app, ui, &cards));
        }
    }
}

/// The start page beside a tool's panel, which took the navigation's place.
pub(crate) fn start_page(app: &mut PapelApp, ui: &mut egui::Ui) {
    let page = app.file.start;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Frame::NONE.inner_margin(egui::Margin { left: 36, right: 36, top: 28, bottom: 28 }).show(ui, |ui| page_body(app, ui, page));
    });
}

/// New: a blank document, a document made from something else, and the templates.
fn new_page(app: &mut PapelApp, ui: &mut egui::Ui) {
    let look = look(ui);
    office::page(ui, &look, tl!("New"), |ui| {
        let mut run = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            for (id, icon, kind) in [
                ("create.blank", "new", ButtonKind::Primary),
                ("create.file", "import", ButtonKind::Quiet),
                ("create.images", "image", ButtonKind::Quiet),
                ("create.clipboard", "paste", ButtonKind::Quiet),
                ("page.combine", "copy", ButtonKind::Quiet),
            ] {
                if theme::hand(office_file::button(ui, &look, icon, command_name(id), kind, true)).clicked() {
                    run = Some(id);
                }
            }
        });
        ui.add_space(22.0);
        crate::home::templates_ui::section(app, ui);
        if let Some(id) = run {
            app.run_command(id);
        }
    });
}

/// Open: a file from this device, then the files opened before.
fn open_page(app: &mut PapelApp, ui: &mut egui::Ui) {
    let look = look(ui);
    office::page(ui, &look, tl!("Open"), |ui| {
        #[cfg(not(target_arch = "wasm32"))]
        if nodalia_cloud_ui::copies::open_copy(ui, "papel", crate::i18n::current().code(), "pdf", |name, data| {
            app.open_bytes(name, None, data.to_vec())
        }) {
            app.leave_file_screen();
            return;
        }
        if theme::hand(office_file::button(ui, &look, "open", tl!("Browse…"), ButtonKind::Primary, true)).clicked() {
            app.open_dialog();
        }
        ui.add_space(22.0);
        crate::home::recent_section(app, ui);
    });
}

/// The document a page is about: its name over where it is saved, or its length before that.
fn summary(app: &PapelApp, ui: &mut egui::Ui) {
    let Some(doc) = app.active_ids().and_then(|(_, id)| app.session.get(id)) else { return };
    let place = doc.path.clone().unwrap_or_else(|| page_count(doc.info.pages.len()));
    let look = look(ui);
    // The summary is painted; this names it for screen readers and tests.
    let drawn = ui.scope(|ui| office_file::summary(ui, &look, "file-text", &doc.name, &place)).response;
    drawn.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{}: {place}", doc.name)));
}

fn page_count(pages: usize) -> String {
    crate::i18n::trn(crate::i18n::current(), pages as u64, "{n} page", "{n} pages")
}

/// Cards that each run a command on the document at the front. A command the document's security
/// forbids now shows as unavailable.
fn command_page(app: &mut PapelApp, ui: &mut egui::Ui, cards: &[(&'static str, &str, &str)]) {
    summary(app, ui);
    command_cards(app, ui, cards);
}

fn command_cards(app: &mut PapelApp, ui: &mut egui::Ui, cards: &[(&'static str, &str, &str)]) {
    let look = look(ui);
    // What a card without a detail of its own says: the state its command changes.
    let state = |id: &str| -> String {
        let Some(doc) = app.active_ids().and_then(|(_, id)| app.session.get(id)) else { return String::new() };
        match id {
            "protect.password" => security(doc).to_owned(),
            "optimize.reduce" => human_size(doc.info.file_size),
            "file.word_count" => page_count(doc.info.pages.len()),
            // What the dialogs these open are about, in the words they use.
            "file.properties" => [tl!("Description"), tl!("Security"), tl!("Fonts")].join(" · "),
            "protect.remove_hidden" => [tl!("Metadata"), tl!("Comments"), tl!("Attachments"), tl!("Hidden layers")].join(" · "),
            _ => String::new(),
        }
    };
    let details: Vec<String> = cards.iter().map(|(id, _, detail)| if detail.is_empty() { state(id) } else { (*detail).to_owned() }).collect();
    let list: Vec<Action> = cards
        .iter()
        .zip(&details)
        .map(|((id, icon, _), detail)| {
            let enabled = papel_engine::commands::command(id).is_some_and(|c| app.command_enabled(c));
            Action::new(icons::ndl_name(icon).unwrap_or("file-text"), command_name(id), detail).enabled(enabled)
        })
        .collect();
    if let Some((id, ..)) = office_file::actions(ui, &look, &list).and_then(|i| cards.get(i)) {
        app.run_command(id);
    }
}

fn security(doc: &papel_engine::Document) -> &'static str {
    if doc.security_summary().is_some() { tl!("Password security") } else { tl!("No security") }
}

/// Info: what the document is, and what can be done to the file as a whole.
fn info_page(app: &mut PapelApp, ui: &mut egui::Ui) {
    let look = look(ui);
    office::page(ui, &look, tl!("Info"), |ui| {
        summary(app, ui);
        if let Some(doc) = app.active_ids().and_then(|(_, id)| app.session.get(id)) {
            let i = &doc.info;
            let text = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).unwrap_or("—").to_owned();
            let (title, author) = (text(&i.title), text(&i.author));
            let (pages, size) = (i.pages.len().to_string(), human_size(i.file_size));
            let rows = [
                (tl!("Title"), title.as_str()),
                (tl!("Author"), author.as_str()),
                (tl!("Pages"), pages.as_str()),
                (tl!("File size"), size.as_str()),
                (tl!("PDF version"), i.pdf_version.as_str()),
                (tl!("Security"), security(doc)),
            ];
            office_file::facts(ui, &look, "document", &rows);
            ui.add_space(24.0);
        }
        command_cards(
            app,
            ui,
            &[
                ("file.properties", "info", ""),
                ("protect.password", "lock", ""),
                ("protect.remove_hidden", "eye-off", ""),
                ("optimize.reduce", "fullscreen-exit", ""),
                ("file.word_count", "type", ""),
            ],
        );
    });
}
