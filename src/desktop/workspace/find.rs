mod catalog;

use super::{tools::Tool, *};
use catalog::{Destination, Task};

const NEED_STUDY: &str = "Solve a spot and choose a decision with live hands first.";
const QUERY_LIMIT: usize = 96;
const ROW: f32 = 56.;
const GAP: f32 = 6.;
const STEP: f32 = ROW + GAP;
const VISIBLE: usize = 6;

enum Experiment {
    Blocked(&'static str),
    NoStudy,
    Ready(Option<&'static str>),
}

pub(super) struct Find {
    query: String,
    matches: Vec<&'static Task>,
    active: usize,
    first: bool,
}

fn glass(ui: &Ui, pos: Pos2, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    ui.painter().circle_stroke(pos - vec2(2., 2.), 6., stroke);
    ui.painter()
        .line_segment([pos + vec2(2., 2.), pos + vec2(8., 8.)], stroke);
}

impl Workspace {
    pub(super) fn find_button(&mut self, ui: &Ui, r: Rect) {
        let response = hit(ui, r, "find");
        let enabled =
            response.enabled() && response.sense.senses_click() && !Popup::is_any_open(ui.ctx());
        response
            .widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Find a task, Command K"));
        let hot = enabled && (response.hovered() || response.has_focus());
        ui.painter().rect_filled(r, 9, PANEL);
        outline(ui, r, 9, if hot { MINT } else { LINE });
        let p = r.left_center();
        glass(ui, p + vec2(19., 0.), if enabled { MINT } else { MUTED });
        heading(
            ui,
            p + vec2(36., 0.),
            "Find",
            15.,
            if enabled { TEXT } else { MUTED },
        );
        if r.width() >= 138. {
            right(ui, r.right_center() - vec2(12., 0.), "Cmd+K", 13., MUTED);
        }
        if !enabled {
            let hint =
                if ui.memory(|m| m.top_modal_layer().is_some()) || Popup::is_any_open(ui.ctx()) {
                    "Close the open panel to use Find."
                } else {
                    "Wait for Library to finish loading to use Find."
                };
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_disabled();
                node.set_description(hint);
            });
            response.on_disabled_hover_text(hint).on_hover_text(hint);
            return;
        }
        if response.has_focus() {
            outline(ui, r.expand(2.), 10, TEXT);
        }
        if response.clicked() {
            self.find_opener = Some(response.id);
            self.find = Some(Find::new());
            ui.ctx().request_repaint();
        }
        response.on_hover_text("Find a task (Command K)");
    }

    pub(super) fn find_task(
        &mut self,
        ui: &mut Ui,
        state: &mut State,
        study: &super::super::model::Setup,
        busy: bool,
        live: bool,
        #[cfg(target_os = "macos")] progress: &mut Option<super::super::live::progress::Panel>,
    ) {
        // Holding Return must neither launch a newly enabled result nor answer its first question.
        if self.find.is_some() {
            self.find_key = ui.input(|i| {
                [Key::Enter, Key::Space, Key::Escape]
                    .into_iter()
                    .find(|&k| i.key_down(k))
            });
        }
        if let Some(key) = self.find_key {
            ui.input_mut(|input| {
                // A repeated Space also sends text to the newly focused query.
                let mut space = false;
                input.events.retain(|event| match event {
                    Event::Key {
                        key: held,
                        repeat: true,
                        ..
                    } if *held == key => {
                        space = key == Key::Space;
                        false
                    }
                    Event::Text(s) if space && s == " " => false,
                    _ => true,
                });
                if !input.key_down(key) {
                    self.find_key = None;
                }
            });
        }
        let ctx = ui.ctx();
        if self.find.is_none()
            && ui.is_enabled()
            && ui.input(|i| {
                i.focused
                    && i.events.iter().any(|event| match event {
                        Event::Key {
                            key: Key::K,
                            pressed: true,
                            repeat: false,
                            modifiers,
                            ..
                        } => modifiers.matches_exact(Modifiers::COMMAND),
                        _ => false,
                    })
            })
            && !ctx.text_edit_focused()
            && ui.memory(|m| m.top_modal_layer().is_none())
            && !Popup::is_any_open(ctx)
        {
            self.find_opener = ui.memory(|m| m.focused());
            self.find = Some(Find::new());
        }
        let Some(find) = &mut self.find else {
            // The workspace is still disabled on the frame that closes Find.
            if self.find_opener.is_some()
                && self.find_key.is_none()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && let Some(id) = self.find_opener.take()
            {
                ui.memory_mut(|m| m.request_focus(id));
            }
            return;
        };
        let quick = if self.page == Page::Practice {
            (false, "Return to Home or Study to start a new set.")
        } else if !playable(state) {
            (false, NEED_STUDY)
        } else if matches!(state, State::Ready(s) if !home::on_target(s)) {
            (true, "Study missed its target. Try five ungraded hands.")
        } else {
            (
                true,
                "Mix decisions from this street in Study, then review your moves.",
            )
        };
        let what_if = match state {
            _ if self.page == Page::Practice => {
                Experiment::Blocked("Return to Study and select a hand first.")
            }
            _ if busy || !ui.is_enabled() || matches!(state, State::Running { .. }) => {
                Experiment::Blocked("Wait for the current Study job to finish.")
            }
            State::Ready(session) if !session.current().hands.is_empty() => {
                match session.experiment_notice(ui) {
                    Some((false, why)) => Experiment::Blocked(why),
                    notice => Experiment::Ready(notice.map(|(_, hint)| hint)),
                }
            }
            _ => Experiment::NoStudy,
        };
        let blocked = if live {
            Some("Open Refine live in Study, then choose End live.")
        } else if busy || matches!(state, State::Running { .. }) {
            Some("Wait for the current Study job to finish.")
        } else {
            None
        };
        // Anchor the search field while the results shrink to fit.
        let id = Id::unique("find task");
        let top = (ctx.content_rect().height() - 584.) * 0.5;
        let modal = Modal::new(id)
            .area(Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., top.max(0.))))
            .frame(Frame::new().fill(PANEL).inner_margin(22).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(160))
            .show(ctx, |ui| {
                find.show(
                    ui,
                    playable(state),
                    quick,
                    what_if,
                    self.tools.as_ref(),
                    blocked,
                )
            });
        let close = modal.should_close();
        // Practice and Table read raw keys. The modal owns input through the closing frame.
        ui.input_mut(|i| {
            i.events.clear();
            i.raw.dropped_files.clear();
        });
        ui.disable();
        if close || modal.inner.is_some() {
            self.find = None;
            if !close && let Some(target) = modal.inner {
                if matches!(target, Destination::Personal) {
                    self.personal.browse();
                    ui.ctx().request_discard("Open personal drills");
                    return;
                }
                #[cfg(target_os = "macos")]
                if matches!(target, Destination::Progress) {
                    *progress = Some(super::super::live::progress::Panel::open(false, false));
                    ui.ctx().request_discard("Review saved progress");
                    return;
                }
                self.find_opener = None;
                self.visit(target.page(), state);
                match target {
                    Destination::Five => {
                        if let State::Ready(session) = state {
                            session.five_hands(ui);
                        }
                    }
                    Destination::WhatIf => {
                        if let State::Ready(session) = state {
                            session.open_experiment();
                        }
                    }
                    Destination::OpeningRate => {
                        if let State::Ready(session) = state {
                            session.open_overall_rate();
                        }
                    }
                    Destination::Lesson(topic) => self.home.launch = Some(topic),
                    Destination::OmahaCall { practice } => self
                        .equity
                        .get_or_insert_with(|| equity::Calculator::new(study))
                        .open_calls(practice),
                    Destination::CfrMethods { long } => {
                        self.tools.get_or_insert_default().compare_methods(ui, long)
                    }
                    Destination::TournamentList => {
                        self.tools.get_or_insert_default().import_tournament()
                    }
                    Destination::OmahaGroups => self.tools.get_or_insert_default().omaha_groups(),
                    Destination::OmahaLocks => self.tools.get_or_insert_default().omaha_locks(),
                    Destination::OmahaMenu => self.tools.get_or_insert_default().omaha_menu(),
                    Destination::OmahaSizes => self.tools.get_or_insert_default().omaha_sizes(),
                    Destination::OmahaSetups => self.tools.get_or_insert_default().omaha_setups(),
                    Destination::AccuracyLesson => {
                        self.tools.get_or_insert_default().open_accuracy()
                    }
                    Destination::SizingLesson => self.tools.get_or_insert_default().open_sizing(),
                    Destination::RaiseSizes => {
                        self.tools.get_or_insert_default().open_raise_sizes()
                    }
                    Destination::RiverLesson => self.tools.get_or_insert_default().open_river(),
                    Destination::AllIn => self.tools.get_or_insert_default().open_all_in(),
                    Destination::Calculator(tool) => {
                        self.tools.get_or_insert_default().select(tool)
                    }
                    Destination::BoardReport => self
                        .review
                        .get_or_insert_with(review::Table::new)
                        .open_board_report(),
                    Destination::Tab(Page::Library) => self.browsing = false,
                    Destination::PlayerReads => {
                        self.browsing = false;
                        library::player_reads(ui);
                    }
                    Destination::Flops => self.browsing = true,
                    Destination::Cash(start) => {
                        self.browsing = false;
                        self.cash.open_from_find(start);
                    }
                    Destination::Saved => {
                        self.browsing = false;
                        self.solutions = Some(solutions::View::new(ui.ctx()));
                    }
                    _ => {}
                }
            }
            ui.ctx().request_discard("Close Find");
        }
    }
}

impl Find {
    fn new() -> Self {
        Self {
            query: String::new(),
            matches: catalog::search(""),
            active: 0,
            first: true,
        }
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        can_practice: bool,
        quick: (bool, &str),
        what_if: Experiment,
        tools: Option<&tools::Tools>,
        blocked: Option<&str>,
    ) -> Option<Destination> {
        let (_, r) = ui.allocate_space(vec2(668., 94.));
        let p = r.min;
        heading(ui, p + vec2(0., 16.), "Find a task", 24., TEXT);
        if button(ui, rect(r.right() - 82., p.y, 82., 32.), "Close", None) {
            ui.close();
        }
        let id = ui.make_persistent_id("task query");
        let first = !ui.is_sizing_pass() && std::mem::take(&mut self.first);
        if first {
            TextEdit::store_state(ui.ctx(), id, Default::default());
            ui.memory_mut(|m| m.request_focus(id));
        }
        // Bound pasted text before egui copies it into single-line layout and undo.
        ui.input_mut(|i| {
            for event in &mut i.events {
                if let Event::Paste(s) | Event::Text(s) = event
                    && let Some((end, _)) = s.char_indices().nth(QUERY_LIMIT)
                {
                    s.truncate(end);
                }
            }
        });
        let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let up = key(Key::ArrowUp);
        let down = key(Key::ArrowDown);
        let enter = ui.memory(|m| m.has_focus(id)) && key(Key::Enter);
        let field = rect(p.x, p.y + 48., r.width(), 46.);
        ui.painter().rect_filled(field, 9, WELL);
        glass(ui, field.left_center() + vec2(23., 0.), MUTED);
        let edit = ui.put(
            field.shrink2(vec2(12., 7.)).with_min_x(p.x + 44.),
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(Frame::NONE)
                .char_limit(QUERY_LIMIT)
                .font(FontId::proportional(18.))
                .align(Align2::LEFT_CENTER)
                .hint_text("Try “what should I call”, “bet sizes” or “ICM”")
                .desired_width(f32::INFINITY),
        );
        edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Search tasks and tools"));
        outline(ui, field, 9, if edit.has_focus() { MINT } else { LINE });
        if edit.changed() {
            self.matches = catalog::search(&self.query);
            self.active = 0;
        }
        let n = self.matches.len();
        let height = if n == 0 {
            124.
        } else {
            n.min(VISIBLE) as f32 * STEP - GAP
        };
        let list = rect(p.x, p.y + 137., r.width(), height);
        let r = r.with_max_y(list.bottom() + 37.);
        ui.expand_to_include_rect(r);
        let title = if self.query.trim().is_empty() {
            "Start here"
        } else {
            "Results"
        };
        heading(ui, p + vec2(0., 117.), title, 15., MUTED);
        label(
            ui,
            r.left_bottom() - vec2(0., 12.),
            "Up / Down to move     Enter to open     Esc to close",
            14.,
            MUTED,
        );
        right(
            ui,
            r.right_bottom() - vec2(0., 12.),
            if self.query.chars().count() == QUERY_LIMIT {
                "Character limit reached"
            } else {
                "On this Mac only"
            },
            14.,
            MUTED,
        );
        if n == 0 {
            heading(ui, p + vec2(16., 189.), "No matching tasks", 20., TEXT);
            label(
                ui,
                p + vec2(16., 223.),
                "Try a shorter phrase like “bluff”, “review” or “odds”.",
                16.,
                MUTED,
            );
            return None;
        }
        if up || down {
            self.active = (self.active + if up { n - 1 } else { 1 }) % n;
            edit.request_focus();
        }
        right(
            ui,
            pos2(r.right(), p.y + 117.),
            format!("{} of {n}", self.active + 1),
            14.,
            MUTED,
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(list));
        child.shrink_clip_rect(list);
        let mut scroll = ScrollArea::vertical();
        child.spacing_mut().item_spacing.y = GAP;
        if first || edit.changed() || up || down {
            let first_row = self
                .active
                .saturating_sub(VISIBLE / 2)
                .min(n.saturating_sub(VISIBLE));
            scroll = scroll.vertical_scroll_offset(first_row as f32 * STEP);
        }
        let mut chosen = None;
        let shown = scroll.show_rows(&mut child, ROW, n, |ui, range| {
            for index in range {
                let mut item = *self.matches[index];
                if matches!(item.destination, Destination::OpeningRate)
                    && matches!(what_if, Experiment::NoStudy)
                {
                    item.destination = Destination::PlayerReads;
                    item.hint =
                        "Try Remove a bluff. After it solves, open What if? → Overall rate.";
                }
                let (enabled, hint) = match item.destination {
                    Destination::Five => quick,
                    Destination::WhatIf | Destination::OpeningRate => match what_if {
                        Experiment::Blocked(why) => (false, why),
                        Experiment::NoStudy => (false, NEED_STUDY),
                        Experiment::Ready(Some(hint))
                            if matches!(item.destination, Destination::WhatIf) =>
                        {
                            (true, hint)
                        }
                        Experiment::Ready(_) => (true, item.hint),
                    },
                    Destination::OmahaGroups => (
                        true,
                        tools
                            .and_then(|t| t.omaha_group_notice())
                            .unwrap_or(item.hint),
                    ),
                    Destination::OmahaMenu | Destination::OmahaLocks => (
                        true,
                        tools
                            .and_then(|t| t.omaha_menu_notice())
                            .unwrap_or(item.hint),
                    ),
                    Destination::OmahaSizes => (
                        true,
                        tools
                            .and_then(|t| t.omaha_size_notice())
                            .unwrap_or(item.hint),
                    ),
                    Destination::AllIn
                    | Destination::RiverLesson
                    | Destination::SizingLesson
                    | Destination::AccuracyLesson => (
                        true,
                        tools
                            .and_then(tools::Tools::lesson_notice)
                            .unwrap_or(item.hint),
                    ),
                    Destination::CfrMethods { long } => tools
                        .and_then(|tools| tools.method_notice(long))
                        .unwrap_or((true, item.hint)),
                    #[cfg(target_os = "macos")]
                    Destination::Progress => blocked.map_or((true, item.hint), |why| (false, why)),
                    Destination::Cash(
                        library::cash::Start::Report | library::cash::Start::Practice,
                    ) => blocked.map_or((true, item.hint), |msg| (false, msg)),
                    Destination::Tab(Page::Practice) if !can_practice => (false, NEED_STUDY),
                    _ => (true, item.hint),
                };
                let (_, tile) = ui.allocate_space(vec2(list.width() - 12., ROW));
                let selected = index == self.active;
                if item.row(ui, tile, enabled, selected, hint) || (selected && enter && enabled) {
                    chosen = Some(item.destination);
                }
            }
        });
        // Keep Enter tied to a visible row after a wheel or trackpad scroll.
        let offset = shown.state.clamped_offset().y / STEP;
        self.active = self
            .active
            .clamp(
                offset.ceil() as usize,
                offset.floor() as usize + VISIBLE - 1,
            )
            .min(n - 1);
        chosen
    }
}

impl Task {
    fn row(&self, ui: &Ui, r: Rect, enabled: bool, selected: bool, hint: &str) -> bool {
        let page = self.destination.page();
        let response = ui.interact(
            r,
            ui.make_persistent_id(self.title),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::Button,
                enabled,
                selected,
                format!("{} · {hint}", self.title),
            )
        });
        let hot = response.hovered() || response.has_focus();
        let color = if !enabled {
            GOLD
        } else if selected {
            MINT
        } else {
            MUTED
        };
        let fill = if selected {
            rgb(26, 65, 68)
        } else if hot {
            rgb(34, 44, 60)
        } else {
            WELL
        };
        ui.painter().rect_filled(r, 8, fill);
        if selected || response.has_focus() {
            outline(ui, r, 8, color);
        }
        icon(ui.painter(), r.left_center() + vec2(24., 0.), page, color);
        heading(
            ui,
            r.min + vec2(47., 17.),
            self.title,
            16.,
            if enabled { TEXT } else { MUTED },
        );
        label(
            ui,
            r.min + vec2(47., 39.),
            hint,
            14.,
            if selected { TEXT } else { MUTED },
        );
        let destination = match page {
            Page::Home if matches!(self.destination, Destination::Lesson(_)) => "Lesson",
            Page::Home => "Home",
            Page::Review => "Review",
            Page::Library => "Library",
            Page::Study => "Study",
            Page::Tools => "Tools",
            _ => "",
        };
        if !destination.is_empty() && self.title != destination {
            right(
                ui,
                r.right_center() - vec2(16., 0.),
                destination,
                14.,
                color,
            );
        }
        enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
}
