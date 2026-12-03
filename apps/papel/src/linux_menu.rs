//! The Linux desktop's global menu: Papel's menus handed to the shared `nodalia-global-menu`
//! exporter, which puts them in the desktop's top bar (Nodalia's). The menus are the in-window
//! bar's, laid out the same way; this file only maps them.
//!
//! A window on Wayland has no global id, so only a registrar that pairs a menu with its window by
//! process can show it: Nodalix's. With any other registrar, none, or one that goes away, the
//! menus stay in (or come back to) the window. Keys stay with the window: the shortcuts run as they
//! do without a global menu.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use nodalia_global_menu::{Action, Entry, GlobalMenu, Menu};
use nodalia_menu::{Backend, CommandRef, Dispatch, Event, MenuBar, Node};

/// What an item is called to the exporter: the command and its params, so the id stays the same
/// while the bar changes around it.
fn id_of(command: &CommandRef) -> String {
    format!("{}\u{1f}{}", command.id, command.params)
}

/// `nodes` as the exporter's entries; the commands they run are collected by id into `commands`.
fn entries(nodes: &[Node], commands: &mut HashMap<String, CommandRef>) -> Vec<Entry> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            Node::Item(it) => {
                let id = id_of(&it.command);
                commands.entry(id.clone()).or_insert_with(|| it.command.clone());
                let mut action = Action::new(id, it.label.clone()).enabled(it.enabled);
                if let Some(on) = it.kind.checked() {
                    action = action.checked(on);
                }
                out.push(Entry::Action(action));
            }
            Node::Separator => out.push(Entry::Separator),
            Node::Submenu { label, children, .. } => out.push(Entry::Submenu(Menu::new(label.clone(), entries(children, commands)))),
            // AppKit's own items (Services, Zoom…) exist only in the Mac layout.
            Node::Standard { .. } => {}
        }
    }
    out
}

/// The bar as the exporter takes it, and its commands by id.
fn menus(bar: &MenuBar) -> (Vec<Menu>, HashMap<String, CommandRef>) {
    let mut commands = HashMap::new();
    let menus = bar.menus.iter().map(|menu| Menu::new(menu.title.clone(), entries(&menu.children, &mut commands))).collect();
    (menus, commands)
}

/// The global menu's [`Backend`].
struct LinuxMenu {
    exporter: GlobalMenu,
    commands: HashMap<String, CommandRef>,
    shown: Arc<AtomicBool>,
    dispatch: Option<Dispatch>,
}

impl Backend for LinuxMenu {
    fn sync(&mut self, bar: &MenuBar) {
        let (menus, commands) = menus(bar);
        self.commands = commands;
        self.exporter.update(&menus);
        self.shown.store(self.exporter.shown(), Ordering::Relaxed);
    }

    fn drain(&mut self) -> Vec<Event> {
        let chosen = self.exporter.take();
        chosen
            .into_iter()
            .filter_map(|id| self.commands.get(&id))
            .map(|command| match &self.dispatch {
                Some(dispatch) => dispatch.chosen(command, None, false, None),
                None => Event::Click(command.clone()),
            })
            .collect()
    }

    fn attach(&mut self, dispatch: Dispatch) {
        self.dispatch = Some(dispatch);
    }
}

/// Export the menus and register them with the desktop's registrar, now and whenever a registrar
/// appears. Does nothing (the menus stay in the window) off Wayland or without a session bus.
pub fn install(ctx: &egui::Context, app: &mut papel_ui_egui::PapelApp, wayland: bool) {
    if !wayland {
        return;
    }
    let wake = ctx.clone();
    let Some(exporter) = GlobalMenu::start(&[], move || wake.request_repaint()) else {
        log::info!("global menu: no session bus; the menus stay in the window");
        return;
    };
    log::info!("global menu: exported; the desktop shows it when its registrar takes it");
    let shown = Arc::new(AtomicBool::new(exporter.shown()));
    let menu = LinuxMenu { exporter, commands: HashMap::new(), shown: shown.clone(), dispatch: None };
    app.install_global_menu(nodalia_menu::NativeMenu::new(Box::new(menu)), shown);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nodalia_menu::{Item, ItemKind, Menu as BarMenu, MenuRole, Platforms};

    fn item(label: &str, id: &str, enabled: bool) -> Node {
        Node::Item(Item {
            command: CommandRef::new(id),
            label: label.into(),
            shortcut: None,
            enabled,
            kind: ItemKind::Check(false),
            role: None,
            platforms: Platforms::ALL,
            layout_shortcut: false,
        })
    }

    fn bar() -> MenuBar {
        MenuBar {
            menus: vec![BarMenu {
                title: "File".into(),
                role: MenuRole::File,
                children: vec![
                    item("New_Doc", "file.new", true),
                    Node::Separator,
                    Node::Submenu {
                        label: "Recent".into(),
                        children: vec![item("a", "file.open", true), item("Soon", "file.soon", false)],
                        role: None,
                        platforms: Platforms::ALL,
                    },
                ],
            }],
            documents: Vec::new(),
        }
    }

    #[test]
    fn the_bar_maps_with_checks_enabled_states_and_submenus() {
        let (menus, commands) = menus(&bar());
        assert_eq!(menus.len(), 1);
        let first = menus.first().map(|m| m.entries.as_slice()).unwrap_or_default();
        assert!(matches!(first.first(), Some(Entry::Action(a)) if a.label == "New_Doc" && a.enabled && a.checked == Some(false)));
        assert!(matches!(first.get(1), Some(Entry::Separator)));
        let Some(Entry::Submenu(recent)) = first.get(2) else { panic!("Recent is a submenu") };
        assert_eq!(recent.title, "Recent");
        assert!(matches!(recent.entries.get(1), Some(Entry::Action(a)) if !a.enabled));
        assert_eq!(commands.len(), 3);
    }

    #[test]
    fn an_item_is_found_again_by_the_id_the_top_bar_reports() {
        let (menus, commands) = menus(&bar());
        let id = match menus.first().and_then(|m| m.entries.first()) {
            Some(Entry::Action(a)) => a.id.clone(),
            _ => String::new(),
        };
        assert_eq!(commands.get(&id).map(|c| c.id.as_str()), Some("file.new"));
    }
}
