//! The AI assistant in the window: the suite's shared chat (`nodalia-assistant`, from
//! nodalia-design `packages/assistant`) working through Papel's automation tools
//! (`papel-automation`), on the documents that are open.
//!
//! The window lends its session to the tools for the length of one call, then brings its tabs up
//! to date. The component draws the tab strip's button, the panel and the Preferences pane, keeps
//! the person's provider, model and key, and runs the loop with the model. The same tools answer
//! the person's own agents over `papel --mcp` when they allowed it in Preferences (off by default,
//! loopback only, with a secret per run).
//!
//! What the model may do is narrower than what `papel-cli mcp` offers: it reads and edits the open
//! documents, and never opens, saves, exports, prints, signs or protects them, runs scripts or
//! actions, or reaches the network. Applying redactions and removing hidden data stay with the
//! person, whose save makes them permanent.
//!
//! Desktop only: a browser build has no keychain and no sockets.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use egui::Context;
use nodalia_assistant::{Assistant, Host, Image, Lang, ToolOutput, ToolSpec};
use papel_automation::{Automation, Content, file_access::AutomationRoots};
use papel_engine::DocId;
use serde_json::{Value, json};

use crate::PapelApp;
use crate::theme::{self, Tokens};

/// The automation tools the assistant gets: they read or edit an open document and nothing else.
/// Providers cap how many tools one request may carry, so this is the everyday set.
const TOOLS: &[&str] = &[
    "doc_list",
    "doc_info",
    "doc_set_info",
    "page_render",
    "render_preview",
    "text_extract",
    "text_find",
    "text_replace",
    "text_word_count",
    "text_paragraphs",
    "text_edit",
    "page_add_text",
    "page_rotate",
    "page_delete",
    "page_move",
    "page_duplicate",
    "page_reverse",
    "page_insert_blank",
    "page_number",
    "page_set_box",
    "doc_header_footer",
    "doc_watermark",
    "doc_background",
    "doc_flatten",
    "content_list",
    "content_update",
    "content_delete",
    "comment_list",
    "comment_add",
    "comment_reply",
    "comment_edit",
    "comment_delete",
    "comment_set_status",
    "comment_mark",
    "bookmark_list",
    "bookmark_add",
    "bookmark_rename",
    "bookmark_delete",
    "bookmark_move",
    "bookmark_from_structure",
    "link_list",
    "link_add",
    "link_delete",
    "links_from_urls",
    "form_fields",
    "form_fill",
    "form_reset",
    "form_add_field",
    "form_set_props",
    "form_delete_field",
    "form_detect_fields",
    "fill_sign_add",
    "redact_mark",
    "redact_clear",
    "doc_hidden_info",
    "measure_distance",
    "measure_area",
    "ocr_recognize",
    "ocr_status",
    "accessibility_check",
    "accessibility_set_alt",
    "accessibility_figures",
    "print_readiness",
];

const GUIDE: &str = "You help with PDF documents in Papel. Work on the document in front unless asked otherwise: \
read it with doc_info and text_extract before changing it, and look at pages with page_render to check your work. \
Every tool takes the document's id in `doc`; pages are numbered from 1. You cannot open, save, export, print, sign or \
protect files, and you only mark text for redaction: the person applies it and saves.";

/// The window's assistant. It is made on the first frame after [`PapelApp::enable_assistant`]:
/// making one reads the person's saved choices and asks the keychain, which tests, snapshots and
/// other hosts must not do.
#[derive(Default)]
pub struct Runtime {
    wanted: bool,
    assistant: Option<Assistant>,
    tools: Option<Automation>,
}

/// The assistant's hands: the automation tools on the window's session.
pub struct Hands<'a> {
    app: &'a mut PapelApp,
    tools: &'a mut Automation,
    lang: Lang,
}

impl Hands<'_> {
    /// Runs one of the allowed tools on the window's documents and brings the tabs up to date.
    fn run(&mut self, name: &str, input: &Value) -> Result<Vec<Content>, String> {
        if !TOOLS.contains(&name) {
            return Err(format!("`{name}` is not available to the assistant"));
        }
        let read_only = papel_automation::tools().iter().any(|t| t.name == name && t.read_only);
        // Text the person is typing on a page is applied first, as Undo does, so the tool sees it.
        if !read_only {
            let open: Vec<(usize, DocId)> = self.app.views.iter().enumerate().map(|(i, v)| (i, v.id)).collect();
            for (i, id) in open {
                if !self.app.close_text_editors(i, id) {
                    return Err("the person is typing on the page; try again when they finish".into());
                }
            }
        }
        let before = self.generations();
        self.tools.swap_session(&mut self.app.session);
        let out = catch_unwind(AssertUnwindSafe(|| self.tools.call(name, input)));
        self.tools.swap_session(&mut self.app.session);
        self.refresh(&before);
        match out {
            Ok(out) => out.map_err(|e| e.to_string()),
            Err(_) => Err("the tool failed unexpectedly; the document is as it was before the call".into()),
        }
    }

    fn generations(&self) -> Vec<(DocId, u64)> {
        self.app.session.docs().iter().map(|d| (d.id, d.edit_generation())).collect()
    }

    /// Redraws the tabs of the documents a tool changed.
    fn refresh(&mut self, before: &[(DocId, u64)]) {
        let app = &mut *self.app;
        for view in &mut app.views {
            let Some(doc) = app.session.get(view.id) else { continue };
            if before.iter().any(|(id, g)| *id == view.id && *g == doc.edit_generation()) {
                continue;
            }
            view.document_changed(&doc.info);
            view.picked_image = None;
            view.image_selection = None;
            view.comments.selected = None;
        }
    }

    fn active_doc(&self) -> Option<DocId> {
        self.app.active_ids().map(|(_, id)| id)
    }
}

/// `value` as the model reads it: the automation's content as one value and its pictures.
fn output(content: Vec<Content>) -> Result<ToolOutput, String> {
    let mut values = Vec::new();
    let mut images = Vec::new();
    for c in content {
        match c {
            Content::Json(v) => values.push(v),
            Content::Png { data, width, height } => {
                values.push(json!({"picture": {"width": width, "height": height}}));
                images.push(Image::png(&data));
            }
        }
    }
    let value = if values.len() == 1 { values.pop().unwrap_or_default() } else { Value::Array(values) };
    let mut out = ToolOutput::from(value);
    out.images = images;
    Ok(out)
}

/// The assistant's definitions of the allowed tools.
fn specs() -> Vec<ToolSpec> {
    papel_automation::tools()
        .into_iter()
        .filter(|t| TOOLS.contains(&t.name))
        .map(|t| ToolSpec {
            name: t.name.into(),
            description: t.description.into(),
            schema: t.input_schema,
            read_only: t.read_only,
            visual: matches!(t.name, "page_render" | "render_preview"),
        })
        .collect()
}

impl Host for Hands<'_> {
    fn app_name(&self) -> &str {
        "Papel"
    }

    fn guide(&self) -> String {
        GUIDE.into()
    }

    fn context(&mut self) -> Result<Value, String> {
        let Some(active) = self.active_doc() else {
            return Ok(json!({"documents": "none are open: ask the person to open one"}));
        };
        let list = output(self.run("doc_list", &json!({}))?)?;
        Ok(json!({"document_in_front": active.0, "open": list.value}))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        specs()
    }

    fn call(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        output(self.run(tool, input)?).map(|o| o.value)
    }

    fn call_rich(&mut self, tool: &str, input: &Value) -> Result<ToolOutput, String> {
        output(self.run(tool, input)?)
    }

    fn describe(&self, tool: &str, _input: &Value) -> Option<String> {
        let spec = papel_automation::tools().into_iter().find(|t| t.name == tool)?;
        if self.lang != Lang::Spanish {
            return Some(spec.title.into());
        }
        let area = match tool.split('_').next().unwrap_or("") {
            "doc" => "Documento",
            "page" => "Páginas",
            "text" => "Texto",
            "content" => "Contenido",
            "comment" => "Comentarios",
            "bookmark" => "Marcadores",
            "link" | "links" => "Enlaces",
            "form" | "fill" => "Formulario",
            "redact" => "Censura",
            "measure" => "Medidas",
            "ocr" => "Reconocimiento de texto",
            "accessibility" => "Accesibilidad",
            "print" => "Impresión",
            _ => "Vista",
        };
        Some(format!("{area}: {}", if spec.read_only { "leer" } else { "cambiar" }))
    }

    fn suggestions(&self, lang: Lang) -> Vec<String> {
        let all: [&str; 4] = match lang {
            Lang::Spanish => [
                "Resume este documento",
                "Numera las páginas abajo a la derecha",
                "Busca los datos personales y márcalos para censurar",
                "Añade comentarios a lo que convenga revisar",
            ],
            Lang::English => [
                "Summarize this document",
                "Number the pages at the bottom right",
                "Find personal details and mark them for redaction",
                "Comment on what should be reviewed",
            ],
        };
        all.iter().map(ToString::to_string).collect()
    }

    fn undo_depth(&mut self) -> usize {
        self.active_doc().and_then(|id| self.app.session.get(id)).map_or(0, papel_engine::Document::undo_depth)
    }

    fn undo(&mut self, steps: usize) -> Result<(), String> {
        let Some(id) = self.active_doc() else { return Err("no document is open".into()) };
        let before = self.generations();
        let mut result = Ok(());
        for _ in 0..steps {
            if let Err(e) = self.app.session.undo(id) {
                result = Err(e.to_string());
                break;
            }
        }
        self.refresh(&before);
        result
    }
}

/// `papel --mcp`: pipes the person's own agent to the open window over stdio, and opens no window of
/// its own. `None` when the program was started for something else.
pub fn agent_pipe() -> Option<std::io::Result<()>> {
    nodalia_assistant::live::wanted().then(|| nodalia_assistant::live::stdio("papel", "Papel"))
}

impl PapelApp {
    /// Turn on the assistant (the desktop app does).
    pub fn enable_assistant(&mut self) {
        self.assistant_rt.wanted = true;
    }

    /// Use this assistant instead of one with the person's saved choices.
    #[cfg(test)]
    pub(crate) fn set_assistant(&mut self, assistant: Assistant) {
        self.assistant_rt.assistant = Some(assistant);
    }

    /// Whether the window offers the chat: the person did not turn it off.
    pub(crate) fn assistant_offered(&self) -> bool {
        self.assistant_rt.assistant.as_ref().is_some_and(|a| a.settings.enabled)
    }

    /// Runs `f` with the assistant and its hands on the app. Both live in the app and the hands
    /// borrow the app, so they are taken out for the duration.
    pub(crate) fn with_assistant<R>(&mut self, f: impl FnOnce(&mut Assistant, &mut Hands) -> R) -> Option<R> {
        let mut assistant = self.assistant_rt.assistant.take()?;
        let mut tools = self.assistant_rt.tools.take().unwrap_or_else(|| Automation::new().with_automation_roots(Some(AutomationRoots::sealed())));
        let lang = lang();
        assistant.lang = lang;
        let mut hands = Hands { app: self, tools: &mut tools, lang };
        let result = f(&mut assistant, &mut hands);
        self.assistant_rt.assistant = Some(assistant);
        self.assistant_rt.tools = Some(tools);
        Some(result)
    }

    /// Once a frame: makes the assistant when it is wanted, runs the model's pending tool calls,
    /// moves its answer along and answers the person's own agents. It waits while a button is held
    /// or a dialog is open, so a tool call never lands in the middle of the person's own edit.
    pub(crate) fn tick_assistant(&mut self, ctx: &Context) {
        if self.assistant_rt.wanted && self.assistant_rt.assistant.is_none() {
            let wake = {
                let ctx = ctx.clone();
                Arc::new(move || {
                    ctx.request_repaint();
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                })
            };
            self.assistant_rt.assistant = Some(Assistant::for_app("papel", wake).reachable_as("papel", env!("CARGO_PKG_VERSION")));
        }
        let busy = self.dialog.as_ref().is_some_and(|d| !matches!(d, crate::Dialog::Preferences)) || ctx.input(|i| i.pointer.any_down());
        if !busy && self.with_assistant(|a, hands| a.poll(hands)).unwrap_or(false) {
            ctx.request_repaint();
        }
    }

    /// Preferences on the Assistant pane.
    fn open_assistant_preferences(&mut self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(crate::dialogs::preferences::pane_id(), "assistant".to_owned()));
        self.dialog = Some(crate::Dialog::Preferences);
    }

    /// The tab strip's button, which opens and closes the chat.
    pub(crate) fn assistant_button(&mut self, ui: &mut egui::Ui, side: f32) {
        let look = look(ui.ctx());
        let label = name();
        let Some(a) = self.assistant_rt.assistant.as_mut() else { return };
        a.lang = lang();
        nodalia_assistant::ui::button_sized(ui, &look, a, side).on_hover_text(label);
    }

    /// The chat, docked at the window's right edge, under the tab strip.
    pub(crate) fn assistant_panel(&mut self, ui: &mut egui::Ui) {
        if !self.assistant_offered() || !self.assistant_rt.assistant.as_ref().is_some_and(|a| a.open) {
            return;
        }
        let look = look(ui.ctx());
        let behind = Tokens::get(ui.ctx()).titlebar;
        let width = nodalia_assistant::ui::PANEL_WIDTH.min((ui.available_width() * 0.45).max(280.0));
        let panel = egui::Panel::right("assistant-panel")
            .resizable(false)
            .exact_size(width)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(behind).inner_margin(egui::Margin { left: 0, right: 8, top: 8, bottom: 8 }));
        let outcome = panel.show(ui, |ui| self.with_assistant(|a, hands| nodalia_assistant::ui::panel(ui, &look, a, hands))).inner;
        if outcome.is_some_and(|o| o.open_preferences) {
            self.open_assistant_preferences(ui.ctx());
        }
    }

    /// The Assistant pane of Preferences. Its choices are the suite's, kept as they are made.
    pub(crate) fn assistant_preferences(&mut self, ui: &mut egui::Ui) {
        let look = look(ui.ctx());
        if let Some(a) = self.assistant_rt.assistant.as_mut() {
            a.lang = lang();
            nodalia_assistant::ui::preferences_page(ui, &look, a, "Papel");
        }
    }
}

/// The interface language, as the assistant's own strings have it.
fn lang() -> Lang {
    Lang::from_code(crate::i18n::current().code())
}

/// "Assistant", in the interface language. The component speaks Spanish itself, so Spanish does
/// not wait for Papel's catalog to have the row.
pub(crate) fn name() -> String {
    match lang() {
        Lang::Spanish => lang().t("Assistant").to_string(),
        Lang::English => crate::i18n::t("Assistant").to_string(),
    }
}

/// Papel's colours and faces, in the shape the suite's components take.
fn look(ctx: &Context) -> nodalia_theme::office::Look {
    let t = Tokens::get(ctx);
    nodalia_theme::office::Look::new(theme::palette(t.kind)).with_bold(theme::semibold(13.0).family)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> PapelApp {
        let mut app = PapelApp::new();
        app.set_assistant(Assistant::with_settings(Default::default(), Arc::new(|| {})));
        let bytes = papel_engine::Session::new().create_from_text("t", "Hello world").unwrap().to_vec();
        app.open_bytes("a.pdf", None, bytes).unwrap();
        app
    }

    #[test]
    fn a_tool_edits_the_window_s_document_in_one_undo_step() {
        let mut app = app();
        app.with_assistant(|_, hands| {
            let doc = hands.active_doc().expect("open").0;
            let before = hands.undo_depth();
            Host::call(hands, "page_rotate", &json!({"doc": doc, "pages": [1], "degrees": 90})).expect("rotate");
            assert_eq!(hands.undo_depth(), before + 1);
            assert_eq!(hands.app.session.docs().len(), 1, "the session is back in the window");
            let shown = hands.call_rich("page_render", &json!({"doc": doc, "page": 1})).expect("render");
            assert_eq!(shown.images.len(), 1);
            hands.undo(1).expect("undo");
            assert_eq!(hands.undo_depth(), before);
        });
    }

    #[test]
    fn files_scripts_and_applying_redactions_are_refused() {
        let mut app = app();
        app.with_assistant(|_, hands| {
            let doc = hands.active_doc().expect("open").0;
            let path = std::env::temp_dir().join("papel-assistant-should-not-exist.pdf");
            let _ = std::fs::remove_file(&path);
            for tool in ["doc_open", "doc_save", "doc_close", "redact_apply", "js_run", "action_run", "sign_document", "command_run"] {
                let got = Host::call(hands, tool, &json!({"doc": doc, "path": path}));
                assert!(got.as_ref().is_err_and(|e| e.contains("not available")), "{tool}: {got:?}");
            }
            assert!(!path.exists());
            assert_eq!(hands.app.session.docs().len(), 1);
        });
    }

    #[test]
    fn a_path_argument_reaches_no_file() {
        let mut app = app();
        app.with_assistant(|_, hands| {
            let doc = hands.active_doc().expect("open").0;
            let got = Host::call(hands, "doc_watermark", &json!({"doc": doc, "image": "/etc/hostname"}));
            assert!(got.is_err(), "{got:?}");
        });
    }

    #[test]
    fn every_listed_tool_exists() {
        let all: Vec<&str> = papel_automation::tools().iter().map(|t| t.name).collect();
        for name in TOOLS {
            assert!(all.contains(name), "{name}");
        }
        assert!(TOOLS.len() < 100);
    }
}
