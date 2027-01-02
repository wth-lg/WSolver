//! A private lab draft. Only public opening-street actions can change here.
mod compare;
mod trial;
mod view;

use super::*;
use crate::desktop::model::Storage;
use compare::Summary;
use std::{collections::BTreeSet, sync::Arc};
use wsolver::navigation::{Decision, Tree};

struct Game {
    draft: Draft,
    methods: methods::Methods,
    share: bool,
    decisions: Vec<Decision>,
    current: usize,
    // Each cut is the exact path to the reply it removes.
    cuts: BTreeSet<Vec<String>>,
}

impl Game {
    fn new(source: &'static str, tree: Tree, method: Method, share: bool) -> Result<Self, String> {
        let draft = Draft::from_tree(source, tree.spot().clone(), &tree)?;
        let mut methods = methods::Methods::default();
        methods.0[0] = method;
        Ok(Self {
            draft,
            methods,
            share,
            decisions: tree.decisions().to_vec(),
            current: 0,
            cuts: BTreeSet::new(),
        })
    }

    fn demo() -> Result<Self, String> {
        let mut spot: wsolver::Spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
        // A stack-sized opening bet keeps the shove out of the raise menu.
        spot.river.bet = vec![50., 100., 300.];
        spot.river.raise_chips = vec![10., 15.];
        let mut ip = spot.river.clone();
        ip.bet = vec![50.];
        ip.raise_chips.clear();
        spot.river_ip = Some(ip);
        spot.raise_cap = 1;
        spot.allin_threshold = 1.;
        Self::new(
            "River demo",
            Tree::new(spot)?,
            Schedule::Stock.into(),
            false,
        )
    }

    fn study(setup: &Setup) -> Result<Self, String> {
        if setup.limits.storage == Storage::I16 {
            return Err("Choose f32 storage in Study before copying into Compact.".into());
        }
        let method = setup
            .limits
            .compact
            .map_or(Schedule::Stock.into(), |m| m.schedule());
        let tree = setup.study_tree()?;
        let current = tree.decision(&setup.line)?.index;
        let mut game = Self::new("Study draft", tree, method, setup.limits.isomorphism)?;
        game.current = current;
        Ok(game)
    }
}

enum Reply {
    Loaded(Box<Game>),
    Compared(Box<[Summary; 2]>),
    Tested(trial::Answer),
}

#[derive(Default)]
pub(super) struct Editor {
    focus_back: bool,
    trial: Option<trial::Trial>,
    game: Option<Box<Game>>,
    copied: Option<Arc<Setup>>,
    job: Option<Job<Reply>>,
    result: Option<Box<[Summary; 2]>>,
    error: Option<String>,
}

impl Editor {
    fn clear(&mut self) {
        self.result = None;
        if let Some(trial) = &mut self.trial {
            trial.answer = None;
        }
        self.error = None;
    }

    fn start(&mut self, job: Result<Job<Reply>, String>) {
        self.clear();
        match job {
            Ok(job) => self.job = Some(job),
            Err(error) => self.error = Some(error),
        }
    }

    fn poll(&mut self, study: &Setup) {
        if let Some(reply) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match reply {
                Ok(Reply::Loaded(game)) => self.game = Some(game),
                Ok(Reply::Compared(result)) => self.result = Some(result),
                Ok(Reply::Tested(answer)) => {
                    if let Some(trial) = &mut self.trial {
                        trial.answer = Some(answer);
                    }
                }
                Err(error) => self.error = Some(error),
            }
        }
        if self.copied.as_deref().is_some_and(|old| old != study) {
            if let Some(job) = &self.job {
                job.stop();
            } else {
                self.copied = None;
            }
            self.game = None;
            self.trial = None;
            self.result = None;
            self.error =
                Some("Study changed. Choose Use Study again to load the new draft.".into());
        }
    }

    pub(super) fn open() -> Self {
        let mut editor = Self {
            focus_back: true,
            ..Self::default()
        };
        editor.demo();
        editor
    }

    fn demo(&mut self) {
        self.clear();
        self.copied = None;
        match Game::demo() {
            Ok(game) => self.game = Some(Box::new(game)),
            Err(error) => self.error = Some(error),
        }
    }

    fn sources(&mut self, form: &Ui, r: Rect, lab: &Lab, study: &Setup) {
        let p = r.min;
        let step = (r.width() + 6.) / 3.;
        let active = self.game.as_ref().map(|g| g.draft.source);
        let source = |i: usize, name, label| {
            let slot = rect(p.x + i as f32 * step, p.y + 36., step - 6., 33.);
            button(form, slot, label, (active == Some(name)).then_some(BLUE))
        };
        if source(0, "River demo", "River demo") {
            self.demo();
        } else if source(1, "Lab setup", "Lab setup") {
            self.game = None;
            self.copied = None;
            self.start(lab.draft.configured().and_then(|spot| {
                let method = lab.methods.0[0];
                let share = lab.share;
                Job::start(form.ctx().clone(), move |_, _| {
                    let game = Game::new("Lab setup", Tree::new(spot)?, method, share)?;
                    Ok(Reply::Loaded(Box::new(game)))
                })
            }));
        } else if source(2, "Study draft", "Use Study") {
            self.game = None;
            self.copied = None;
            let job = study.check_size().and_then(|_| {
                let setup = Arc::new(study.clone());
                self.copied = Some(setup.clone());
                Job::start(form.ctx().clone(), move |_, _| {
                    Ok(Reply::Loaded(Box::new(Game::study(&setup)?)))
                })
            });
            self.start(job);
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, lab: &Lab, study: &Setup) -> bool {
        let running = self.job.is_some();
        self.poll(study);
        let left = body.with_max_x(body.left() + body.width() * 0.34);
        panel(ui, left);
        let r = left.shrink(16.);
        let mut form = ui.new_child(UiBuilder::new().max_rect(r).id_salt("line settings"));
        if self.job.is_some() {
            form.disable();
        }
        if std::mem::take(&mut self.focus_back) {
            let id = form.make_persistent_id("Back to lab");
            form.memory_mut(|m| m.request_focus(id));
        }
        let escape = (form.is_enabled() || self.trial.is_some())
            && !Popup::is_any_open(ui.ctx())
            && form.memory(|m| {
                m.allows_interaction(form.layer_id())
                    && !LIMIT_FIELDS
                        .iter()
                        .any(|key| m.has_focus(form.make_persistent_id(*key)))
            })
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let p = r.min;
        let (title, back) = if self.trial.is_some() {
            ("Fewer sizes", "Back to edits")
        } else {
            ("Edit lines", "Back to lab")
        };
        heading(&form, p + vec2(0., 13.), title, 21., TEXT);
        if escape || button(&form, rect(r.right() - 112., p.y, 112., 28.), back, None) {
            if let Some(job) = &self.job {
                job.stop();
            } else if self.trial.is_some() {
                self.leave_trial(ui);
            } else {
                return false;
            }
        }
        let mut enter = false;
        if let Some(trial) = &mut self.trial {
            let (changed, submit) = trial.limit(&mut form, r);
            enter = submit;
            if changed {
                self.clear();
            }
        } else {
            self.sources(&form, r, lab, study);
        }
        let run = r.with_min_y(r.bottom() - 42.);
        if let Some(game) = &mut self.game {
            game.draft.preview(&form, r);
            heading(
                &form,
                pos2(p.x, r.bottom() - 277.),
                "Compact method",
                15.,
                TEXT,
            );
            let edit = game
                .draft
                .settings(&mut form, r, &mut game.methods, &mut game.share, None);
            if edit.limits || edit.method {
                self.clear();
                if edit.oversized {
                    self.error =
                        Some("Enter a shorter number. The pasted value was cleared.".into());
                }
            }
        }
        if let Some(job) = &self.job {
            let name = if job.stopping() {
                "Stopping…"
            } else {
                "Cancel"
            };
            if button(ui, run, name, Some(CORAL)) {
                job.stop();
            }
        } else if let (Some(trial), Some(game)) = (&self.trial, &self.game) {
            if trial.answer.is_some() {
                if running {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Change sizes")));
                }
                if button(ui, run, "Change sizes", None) {
                    self.clear();
                }
            } else if button(ui, run, "Compare menus", Some(MINT)) || enter {
                let job = trial.run(ui.ctx().clone(), game);
                self.start(job);
            }
        } else if let Some(game) = &mut self.game {
            if button(
                ui,
                run.with_max_x(run.center().x - 4.),
                "Compare lines",
                Some(MINT),
            ) {
                let job = game.compare(ui.ctx().clone());
                self.start(job);
            } else if button(ui, run.with_min_x(run.center().x + 4.), "Reset edits", None) {
                game.cuts.clear();
                game.current = 0;
                self.clear();
            }
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }
        self.output(ui, body.with_min_x(left.right() + 14.));
        true
    }
}
