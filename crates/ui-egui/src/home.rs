//! Home: recent files, recommended and pinned tools and pinned folders (local only, never another
//! app's list). The File screen (`crate::backstage`) shows it.

use egui::{Align2, CornerRadius, Rect, Sense, vec2};
use papel_engine::catalog;

use crate::theme::{self, Tokens};
use crate::{PapelApp, icons, panels::human_size, widgets};

pub mod folders_ui;
pub mod templates_ui;

const RECOMMENDED: [&str; 5] = ["organize", "comment", "form", "edit", "protect"];

/// A soft shadow that rises on hover and settles when the card is pressed.
pub(crate) fn card_lift(ui: &egui::Ui, t: &Tokens, rect: Rect, press: theme::Press) {
    let lift = press.hover * (1.0 - press.down);
    if lift > 0.04 {
        let shadow = egui::Shadow { offset: [0, 3], blur: (14.0 * lift) as u8, spread: 0, color: t.page_shadow.gamma_multiply(0.85 * lift) };
        ui.painter().add(shadow.as_shape(rect, CornerRadius::same(10)));
    }
}

/// Render a single tool card with the standard lift, styling, icon, title, description, and action.
/// If `allow_unpin` is true, an unpin button is always accessible in the top right corner.
fn tool_card(app: &mut PapelApp, ui: &mut egui::Ui, t: &Tokens, g: &'static catalog::ToolGroup, allow_unpin: bool) -> Option<&'static str> {
    let (rect, resp) = ui.allocate_exact_size(vec2(190.0, 104.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!(g.label)));
    let press = theme::Press::track(ui, &resp);
    card_lift(ui, t, rect, press);
    let fill = press.fill(t.soft(t.panel), t.hover, t.pressed);
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    let body = rect.translate(press.offset());
    let color = egui::Color32::from_rgb(g.hue[0], g.hue[1], g.hue[2]);
    icons::paint(ui, Rect::from_min_size(body.min + vec2(14.0, 14.0), vec2(22.0, 22.0)), g.icon, 21.0, color);

    let mut unpin_clicked = false;
    if allow_unpin {
        let unpin_rect = Rect::from_center_size(body.right_top() + vec2(-18.0, 18.0), vec2(22.0, 22.0));
        let unpin_resp = ui.interact(unpin_rect, ui.scope_id().with(("unpin_card_btn", g.id)), Sense::click());
        unpin_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Unpin tool")));
        if unpin_resp.hovered() {
            ui.painter().rect_filled(unpin_rect, CornerRadius::same(4), t.pressed);
        }
        icons::paint(ui, unpin_rect.shrink(4.0), "x", 14.0, t.icon);
        if unpin_resp.on_hover_text(tl!("Unpin from Home")).clicked() {
            unpin_clicked = true;
        }
    }

    let mut title_job = egui::text::LayoutJob::simple_singleline(tl!(g.label).to_owned(), theme::semibold(13.5), t.text);
    title_job.wrap = egui::text::TextWrapping { max_width: body.width() - 58.0, max_rows: 1, break_anywhere: true, ..Default::default() };
    let title = ui.fonts_mut(|f| f.layout_job(title_job));
    let title_elided = title.elided;
    ui.painter().galley(body.min + vec2(44.0, 25.0 - title.size().y * 0.5), title, t.text);
    let blurb = g.sections.first().map(|s| s.items.iter().take(3).map(|i| tl!(i.label)).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
    // Fixed-height cards must leave room for their action in every language.
    let mut job = egui::text::LayoutJob::simple(blurb.clone(), theme::regular(11.5), t.text_muted, body.width() - 28.0);
    job.wrap.max_rows = 2;
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let blurb_elided = galley.elided;
    ui.painter().galley(body.min + vec2(14.0, 46.0), galley, t.text_muted);
    ui.painter().text(body.left_bottom() + vec2(14.0, -14.0), Align2::LEFT_CENTER, tl!("Use now"), theme::medium(12.0), t.accent_text);
    let resp = if title_elided || blurb_elided { resp.on_hover_text(format!("{}\n{blurb}", tl!(g.label))) } else { resp };
    if unpin_clicked {
        Some(g.id)
    } else {
        if theme::hand(resp).clicked() {
            app.select_tool(g.id);
        }
        None
    }
}

/// The Home page: the welcome, the recommended and pinned tools, the pinned folders and the
/// recent files. New has the templates and Open the files on this device.
pub(crate) fn body(app: &mut PapelApp, ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(tl!("Welcome to Papel")).font(theme::regular(28.0)));
    ui.label(
        egui::RichText::new(tl!("An open-source PDF workbench — local, private, and scriptable.")).color(t.text_muted).font(theme::regular(14.0)),
    );
    ui.add_space(20.0);
    // The recent files come first, as in the other office apps.
    if app.recent_limit > 0 {
        recent_section(app, ui);
        ui.add_space(26.0);
    }
    ui.label(egui::RichText::new(tl!("Recommended tools")).font(theme::semibold(15.0)));
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        for id in RECOMMENDED {
            if app.is_tool_pinned(id) {
                continue;
            }
            let Some(g) = catalog::group(id) else { continue };
            tool_card(app, ui, &t, g, false);
        }
    });
    ui.add_space(26.0);
    pinned_section(app, ui, &t);
    #[cfg(not(target_arch = "wasm32"))]
    {
        ui.add_space(26.0);
        crate::folders_ui::section(app, ui);
    }
    ui.add_space(20.0);
    widgets::section_title(ui, tl!("Privacy"));
    ui.label(
        egui::RichText::new(tl!("Papel works offline. No telemetry, no account, and no cloud processing unless you add a provider."))
            .color(t.text_muted),
    );
}

fn pinned_section(app: &mut PapelApp, ui: &mut egui::Ui, t: &Tokens) {
    let mut unpin_tool = None;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!("Pinned Tools")).font(theme::semibold(15.0)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::ghost_button(ui, "pin", tl!("Pin a tool…")).clicked() {
                app.dialog = Some(crate::Dialog::PinTool);
            }
        });
    });
    ui.add_space(4.0);
    if app.pinned_tools.is_empty() {
        ui.label(egui::RichText::new(tl!("Pin your favorite tools here for quick access.")).color(t.text_muted));
    } else {
        ui.add_space(6.0);
        let pinned = app.pinned_tools.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
            for id in &pinned {
                let Some(g) = catalog::group(id) else { continue };
                if let Some(to_unpin) = tool_card(app, ui, t, g, true) {
                    unpin_tool = Some(to_unpin);
                }
            }
        });
    }
    if let Some(id) = unpin_tool {
        app.unpin_tool(id);
    }
}

/// The room a recent file's first page has in its row.
const RECENT_THUMB: egui::Vec2 = vec2(42.0, 48.0);

/// A page fitted in `slot`, with a hairline that keeps white paper apart from a white row.
fn paint_page(ui: &egui::Ui, t: &Tokens, slot: Rect, texture: egui::TextureId, size: egui::Vec2) {
    let scale = (slot.width() / size.x.max(1.0)).min(slot.height() / size.y.max(1.0));
    let page = Rect::from_center_size(slot.center(), size * scale);
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture, page, uv, egui::Color32::WHITE);
    ui.painter().rect_stroke(page, CornerRadius::same(2), egui::Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
}

/// The recent files, newest first, each with a button that forgets it. Nothing when Preferences
/// turns the list off (#5572).
pub(crate) fn recent_section(app: &mut PapelApp, ui: &mut egui::Ui) {
    if app.recent_limit == 0 {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let mut clear = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!("Recent")).font(theme::semibold(15.0)));
        if !app.recent.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let resp = widgets::ghost_button(ui, "trash-2", tl!("Clear"));
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Clear Recent Files")));
                clear = resp.on_hover_text(tl!("Clear Recent Files")).clicked();
            });
        }
    });
    ui.add_space(8.0);
    if app.recent.is_empty() {
        ui.label(egui::RichText::new(tl!("Files you open in Papel appear here. Drop a PDF anywhere to open it.")).color(t.text_muted));
    }
    let mut open = None;
    let mut remove = None;
    // Thumbnails need a taller row; without them the list keeps its compact one.
    let thumbnails = app.recent_thumbnails && cfg!(not(target_arch = "wasm32"));
    app.recent_thumbs.set_enabled(thumbnails);
    let (row, text_x) = if thumbnails { (60.0, 60.0) } else { (46.0, 46.0) };
    for r in app.recent.iter().take(app.recent_limit) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &r.name));
        let press = theme::Press::track(ui, &resp);
        // The row, not its response: the pointer stays "in" the row over its remove button.
        let hovered = ui.rect_contains_pointer(rect);
        if hovered && press.hover < 0.04 && press.down < 0.04 {
            // The remove button sits in the row, so the row response may not be hovered.
            ui.painter().rect_filled(rect, CornerRadius::same(8), t.hover);
        } else {
            press.wash(ui, rect, 8, false);
        }
        if hovered {
            // Remove just this file from the list (#430); the file itself is untouched.
            let x_rect = Rect::from_center_size(rect.right_center() - vec2(26.0, 0.0), vec2(28.0, 28.0));
            let x = ui.interact(x_rect, ui.scope_id().with(("remove-recent", &r.path)), Sense::click());
            let label = crate::i18n::fmt(tl!("Remove {name} from Recent"), &[("name", &r.name)]);
            x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            if x.hovered() {
                ui.painter().rect_filled(x_rect, CornerRadius::same(6), t.pressed);
            }
            icons::paint(ui, x_rect.shrink(6.0), "x", 16.0, t.icon);
            if x.on_hover_text(tl!("Remove from Recent")).clicked() {
                remove = Some(r.path.clone());
            }
        }
        let body = rect.translate(press.offset());
        // Only rows on screen ask for theirs, so a long list draws no more than it shows.
        let thumb = if thumbnails && ui.is_rect_visible(rect) { app.recent_thumbs.get(ui.ctx(), &r.path) } else { None };
        let slot = Rect::from_center_size(egui::pos2(body.left() + text_x * 0.5 - 1.0, body.center().y), RECENT_THUMB);
        match thumb {
            Some((texture, size)) => paint_page(ui, &t, slot, texture, size),
            None => {
                let icon = Rect::from_center_size(slot.center(), vec2(24.0, 24.0));
                icons::paint(ui, icon, "file-text", 22.0, egui::Color32::from_rgb(0xE0, 0x3E, 0x3E));
            }
        }
        // Room on the right for the remove button.
        let detail = ui.painter().text(
            body.right_center() - vec2(48.0, 0.0),
            Align2::RIGHT_CENTER,
            format!("{}  ·  {}", crate::i18n::trn(crate::i18n::current(), r.pages as u64, "{n} page", "{n} pages"), human_size(r.size)),
            theme::regular(12.0),
            t.text_muted,
        );
        // The name and path stop short of the page count; hovering shows the whole path.
        let width = detail.left() - 16.0 - (body.left() + text_x);
        widgets::row_text(ui, body.left_center() + vec2(text_x, -8.0), r.name.as_str(), theme::medium(13.5), t.text, width);
        widgets::row_text(ui, body.left_center() + vec2(text_x, 9.0), r.path.as_str(), theme::regular(11.0), t.text_faint, width);
        if theme::hand(resp).on_hover_text(&r.path).clicked() {
            open = Some(r.path.clone());
        }
    }
    if let Some(p) = open {
        app.open_recent(&p);
    }
    if let Some(p) = remove {
        app.recent.retain(|r| r.path != p);
    }
    if clear {
        app.execute("file.clear_recent");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review_home_harness() -> egui_kittest::Harness<'static, PapelApp> {
        crate::i18n::set_current(crate::i18n::Lang::EN);
        let mut app = PapelApp::new();
        app.pinned_tools = vec!["edit".into()];
        let mut fonts = false;
        egui_kittest::Harness::builder().with_size(vec2(1500.0, 2600.0)).build_ui_state(
            move |ui, app| {
                if !fonts {
                    ui.ctx().set_fonts(theme::font_definitions());
                    fonts = true;
                }
                body(app, ui);
            },
            app,
        )
    }

    #[test]
    fn review_pinned_recommended_tools_appear_once() {
        use egui_kittest::kittest::Queryable;
        let mut h = review_home_harness();
        h.run_steps(3);
        assert_eq!(h.get_all_by_label("Edit a PDF").count(), 1);
    }

    #[test]
    fn review_a_pinned_tool_can_be_unpinned_without_hover() {
        use egui_kittest::kittest::Queryable;
        let mut h = review_home_harness();
        h.run_steps(3);
        h.get_by_label("Unpin tool").click();
        h.run_steps(2);
        assert!(h.state().pinned_tools.is_empty());
    }

    #[test]
    fn translated_card_description_leaves_room_for_the_action() {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let de = crate::i18n::Lang::from_code("de").unwrap();
        crate::i18n::set_current(de);
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::font_definitions());
        let mut app = PapelApp::new();
        let blurb = catalog::group("form")
            .unwrap()
            .sections
            .first()
            .unwrap()
            .items
            .iter()
            .take(3)
            .map(|item| crate::i18n::tr(de, item.label))
            .collect::<Vec<_>>()
            .join(" · ");
        let output = ctx
            .run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0))), ..Default::default() }, |ui| {
                body(&mut app, ui)
            });
        crate::i18n::set_current(crate::i18n::Lang::EN);
        let text_shapes: Vec<_> =
            output.shapes.iter().filter_map(|shape| if let egui::Shape::Text(text) = &shape.shape { Some(text) } else { None }).collect();
        let description = text_shapes.iter().find(|text| text.galley.job.text == blurb).unwrap();
        let action = text_shapes
            .iter()
            .find(|text| text.galley.job.text == crate::i18n::tr(de, "Use now") && (text.pos.x - description.pos.x).abs() < 0.1)
            .unwrap();
        assert!(description.galley.rows.len() <= 2);
        assert!(
            description.pos.y + description.galley.size().y + 4.0 <= action.pos.y,
            "the translated description must leave a visible gap before its action"
        );
        output.drop_without_applying_deltas();
    }
}
