use super::*;
use crate::icons::{self, Icon};
use crate::preferences::Preferences;
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Add,
    Insert(Kind, Pos2),
    Copy,
    Paste,
    Duplicate,
    Delete,
    Group,
    Ungroup,
    Front,
    Back,
    AlignX,
    AlignY,
    Distribute,
    Output,
    Disconnect,
    Hide,
    Lock,
}
pub fn menu(
    ui: &mut Ui,
    area: Rect,
    graph: bool,
    selected: bool,
    prefs: &Preferences,
) -> Option<Action> {
    use Action::*;
    let id = egui::Id::unique(("studio-actions", graph));
    let open =
        graph && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| prefs.pressed(i, "Shift+A"));
    let point = ui
        .ctx()
        .pointer_interact_pos()
        .filter(|p| area.contains(*p));
    if open || (ui.input(|i| i.pointer.secondary_clicked()) && point.is_some()) {
        ui.data_mut(|d| d.insert_temp(id, point.unwrap_or(area.center())));
        egui::Popup::open_id(ui.ctx(), id);
    }
    let at = ui.data(|d| d.get_temp::<Pos2>(id)).unwrap_or(area.center());
    let mut result = None;
    egui::Popup::new(id, ui.ctx().clone(), at, ui.layer_id())
        .kind(egui::PopupKind::Menu)
        .style(egui::containers::menu::menu_style)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .open_memory(None)
        .show(|ui| {
            ui.set_min_width(188.);
            let mut rows = vec![];
            if graph {
                ui.strong("Node library");
                if let Some(kind) = library(
                    ui,
                    (ui.ctx().content_rect().height() - 440.).clamp(110., 300.),
                ) {
                    result = Some(Insert(kind, at));
                }
                ui.separator();
            } else {
                rows.push((Add, Icon::Plus, "Add rectangle"));
            }
            rows.push((Paste, Icon::Copy, "Paste"));
            if selected {
                rows.extend([
                    (Copy, Icon::Copy, "Copy"),
                    (Duplicate, Icon::Copy, "Duplicate"),
                    (Group, Icon::Group, "Group"),
                    (Ungroup, Icon::Folder, "Ungroup"),
                    (Front, Icon::Move, "Bring to front"),
                    (Back, Icon::Move, "Send to back"),
                    (AlignX, Icon::Scale, "Align left"),
                    (AlignY, Icon::Scale, "Align top"),
                    (Distribute, Icon::Local, "Distribute horizontally"),
                ]);
                if graph {
                    rows.extend([
                        (Output, Icon::Image, "Set output"),
                        (Disconnect, Icon::Empty, "Disconnect inputs"),
                    ]);
                } else {
                    rows.extend([
                        (Hide, Icon::Viewport, "Toggle visibility"),
                        (Lock, Icon::Inspector, "Toggle lock"),
                    ]);
                }
                rows.push((Delete, Icon::Trash, "Delete"));
            }
            for (action, icon, label) in rows {
                ui.horizontal(|ui| {
                    icons::mark(ui, icon, if action == Delete { icons::RED } else { BLUE });
                    let key = match action {
                        Copy => "Ctrl+C",
                        Paste => "Ctrl+V",
                        Duplicate => "Ctrl+D",
                        Delete => "Delete",
                        Group => "Ctrl+G",
                        Ungroup => "Ctrl+Shift+G",
                        Front => "PageUp",
                        Back => "PageDown",
                        AlignX => "Alt+X",
                        AlignY => "Alt+Y",
                        Distribute => "Alt+D",
                        Output => "O",
                        Disconnect => "X",
                        Hide => "H",
                        Lock => "Ctrl+L",
                        _ => "",
                    };
                    if ui
                        .add(egui::Button::new(label).shortcut_text(prefs.binding(key)))
                        .clicked()
                    {
                        result = Some(action);
                        ui.close();
                    }
                });
            }
        });
    if result.is_none() && !ui.ctx().egui_wants_keyboard_input() {
        result = ui.input(|i| {
            if prefs.pressed(i, "Ctrl+V") {
                return Some(Paste);
            }
            if !selected {
                return None;
            }
            for (key, action) in [
                ("Ctrl+C", Copy),
                ("Ctrl+D", Duplicate),
                ("Ctrl+G", Group),
                ("Ctrl+Shift+G", Ungroup),
                ("Delete", Delete),
                ("PageUp", Front),
                ("PageDown", Back),
                ("Alt+X", AlignX),
                ("Alt+Y", AlignY),
                ("Alt+D", Distribute),
                (
                    if graph { "O" } else { "H" },
                    if graph { Output } else { Hide },
                ),
                (
                    if graph { "X" } else { "Ctrl+L" },
                    if graph { Disconnect } else { Lock },
                ),
            ] {
                if prefs.pressed(i, key) {
                    return Some(action);
                }
            }
            None
        });
    }
    result
}
#[derive(Default)]
pub struct Nodes {
    pub multiple: Vec<u32>,
    clip: Vec<Node>,
}
impl Nodes {
    pub fn select(&mut self, graph: &Graph, selected: u32, extend: bool) {
        if !extend {
            self.multiple.clear();
        }
        let group = graph
            .nodes
            .iter()
            .find(|n| n.id == selected)
            .and_then(|n| n.group);
        for n in &graph.nodes {
            if (n.id == selected || group.is_some() && group == n.group)
                && !self.multiple.contains(&n.id)
            {
                self.multiple.push(n.id);
            }
        }
    }
    pub fn execute(&mut self, graph: &mut Graph, selected: &mut u32, action: Action, at: Vec2) {
        use Action::*;
        self.multiple
            .retain(|id| graph.nodes.iter().any(|n| n.id == *id));
        if !self.multiple.contains(selected) {
            self.select(graph, *selected, false);
        }
        let ids = self.multiple.clone();
        let subset = || {
            graph
                .nodes
                .iter()
                .filter(|n| ids.contains(&n.id))
                .cloned()
                .collect::<Vec<_>>()
        };
        let current = subset();
        if current.is_empty() {
            return;
        }
        match action {
            Insert(..) | Duplicate | Paste => {
                let mut batch = match action {
                    Insert(kind, _) => vec![Node {
                        kind,
                        position: at.into(),
                        ..Default::default()
                    }],
                    Duplicate => current,
                    _ => self.clip.clone(),
                };
                if batch.is_empty() || batch.len() + graph.nodes.len() > 128 {
                    return;
                }
                let mapping = batch
                    .iter()
                    .map(|n| n.id)
                    .zip((0..256).filter(|id| !graph.nodes.iter().any(|n| n.id == *id)))
                    .collect::<HashMap<_, _>>();
                self.multiple.clear();
                let offset = if matches!(action, Insert(..)) {
                    Vec2::ZERO
                } else {
                    vec2(34., 38.)
                };
                for n in &mut batch {
                    n.id = mapping[&n.id];
                    n.group = None;
                    n.position = (Vec2::from(n.position) + offset).into();
                    for id in n.inputs.iter_mut().flatten() {
                        if let Some(new) = mapping.get(id) {
                            *id = *new;
                        }
                    }
                    self.multiple.push(n.id);
                }
                *selected = batch[0].id;
                graph.nodes.extend(batch);
            }
            Copy => self.clip = current,
            Output => graph.output = *selected,
            Delete if ids.len() < graph.nodes.len() => {
                graph.nodes.retain(|n| !ids.contains(&n.id));
                for n in &mut graph.nodes {
                    for i in &mut n.inputs {
                        if i.is_some_and(|id| ids.contains(&id)) {
                            *i = None;
                        }
                    }
                }
                if ids.contains(&graph.output) {
                    graph.output = graph.nodes[0].id;
                }
                *selected = graph.output;
                self.multiple.clear();
            }
            Front | Back => graph
                .nodes
                .sort_by_key(|n| ids.contains(&n.id) == (action == Front)),
            Group | Ungroup => {
                let group = (action == Group).then(|| {
                    (1..=129)
                        .find(|&g| !graph.nodes.iter().any(|n| n.group == Some(g)))
                        .unwrap()
                });
                for n in &mut graph.nodes {
                    if ids.contains(&n.id) {
                        n.group = group;
                    }
                }
            }
            Disconnect => {
                for n in &mut graph.nodes {
                    if ids.contains(&n.id) {
                        n.inputs = [None; 3];
                    }
                }
            }
            AlignX | AlignY | Distribute => {
                let axis = usize::from(action == AlignY);
                let mut set = graph
                    .nodes
                    .iter_mut()
                    .filter(|n| ids.contains(&n.id))
                    .collect::<Vec<_>>();
                set.sort_by(|a, b| a.position[axis].total_cmp(&b.position[axis]));
                let start = set[0].position[axis];
                let step = if action == Distribute && set.len() > 1 {
                    (set.last().unwrap().position[0] - start) / (set.len() - 1) as f32
                } else {
                    0.
                };
                for (i, n) in set.iter_mut().enumerate() {
                    n.position[axis] = start + i as f32 * step;
                }
            }
            _ => {}
        }
    }
}

#[test]
fn duplicating_graph_selection_remaps_internal_links_and_preserves_output() {
    let mut g = Graph::default();
    let mut selected = 0;
    let mut tools = Nodes::default();
    tools.select(&g, 0, false);
    tools.select(&g, 1, true);
    tools.execute(&mut g, &mut selected, Action::Group, Vec2::ZERO);
    assert!(g.nodes[0].group.is_some());
    tools.execute(&mut g, &mut selected, Action::Duplicate, Vec2::ZERO);
    assert_eq!(g.output, 1);
    assert_eq!(g.nodes.len(), 4);
    assert_eq!(g.nodes[3].inputs[0], Some(g.nodes[2].id));
    tools.execute(&mut g, &mut selected, Action::Delete, Vec2::ZERO);
    assert_eq!(g.nodes.len(), 2);
}
