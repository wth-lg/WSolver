//! A private lab draft. Only public opening-street actions can change here.
mod compare;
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
        let tree = setup.tree()?;
        let current = tree.decision(&setup.line)?.index;
        let mut game = Self::new("Study draft", tree, method, setup.limits.isomorphism)?;
        game.current = current;
        Ok(game)
    }
}

enum Reply {
    Loaded(Box<Game>),
    Compared(Box<[Summary; 2]>),
}

#[derive(Default)]
pub(super) struct Editor {
    focus_back: bool,
    game: Option<Box<Game>>,
    copied: Option<Arc<Setup>>,
    job: Option<Job<Reply>>,
    result: Option<Box<[Summary; 2]>>,
    error: Option<String>,
}

impl Editor {
    fn clear(&mut self) {
        self.result = None;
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
        let escape = form.is_enabled()
            && !Popup::is_any_open(ui.ctx())
            && form.memory(|m| {
                m.allows_interaction(form.layer_id())
                    && !LIMIT_FIELDS
                        .iter()
                        .any(|key| m.has_focus(form.make_persistent_id(*key)))
            })
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let p = r.min;
        heading(&form, p + vec2(0., 13.), "Edit lines", 21., TEXT);
        if escape
            || button(
                &form,
                rect(r.right() - 112., p.y, 112., 28.),
                "Back to lab",
                None,
            )
        {
            return false;
        }
        self.sources(&form, r, lab, study);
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
            let (changed, oversized) =
                game.draft
                    .settings(&mut form, r, &mut game.methods, &mut game.share, false);
            if changed {
                self.clear();
                if oversized {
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
