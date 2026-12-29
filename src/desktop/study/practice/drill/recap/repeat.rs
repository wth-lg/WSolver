use super::*;

pub(super) struct Round {
    rows: Vec<usize>,
    done: usize,
    close: usize,
    before: f64,
    after: f64,
}

impl Round {
    pub(super) fn new(picks: &[Pick]) -> Self {
        let mut rows = Vec::new();
        let mut before = 0.;
        for (row, pick) in picks.iter().enumerate() {
            if let Some(loss) = pick.grade.loss()
                && loss > CLOSE
            {
                rows.push(row);
                before += f64::from(loss);
            }
        }
        Self {
            rows,
            done: 0,
            close: 0,
            before,
            after: 0.,
        }
    }

    fn total(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn current(&self) -> Option<usize> {
        self.rows.get(self.done).copied()
    }

    pub(super) fn review(&self, ui: &Ui) -> bool {
        let back = "Back to results";
        let modal=Modal::new(Id::unique("retry comparison"))
            .frame(Frame::new().inner_margin(26).corner_radius(16).fill(PANEL).stroke(Stroke::new(1.,LINE)))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(),|ui|{
                let r=ui.allocate_space(vec2(570.,288.)).1;
                ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
                    node.set_modal();
                    node.set_label("Retry complete");
                });
                let at=|y| r.min+vec2(0.,y);
                heading(ui,at(15.),"Retry complete",25.,TEXT);
                let score=format!("{} of {} within {CLOSE} bb",self.close,self.total());
                right(ui,r.right_top()+vec2(0.,15.),&score,17.,MINT);
                let title="Total EV loss on the same decisions";
                heading(ui,at(63.),title,17.,TEXT);
                readout(ui,r.with_max_y(r.top()+80.),"retry result",||format!("Retry complete. {score}. {title}."));
                let max=self.before.max(self.after);
                for (i,(label,value,ink)) in [("First attempts",self.before,GOLD),("This retry",self.after,if self.after<=self.before {MINT} else {GOLD})].into_iter().enumerate(){
                    let y=r.top()+105.+i as f32*47.;
                    let area=rect(r.left(),y-22.,r.width(),43.);
                    ui.painter().rect_filled(area,9,WELL);
                    heading(ui,pos2(r.left()+14.,y),label,16.,TEXT);
                    let bar=rect(r.left()+151.,y-5.,240.,10.);
                    ui.painter().rect_filled(bar,5,LINE);
                    if value>0. {
                        ui.painter().rect_filled(bar.with_max_x(bar.left()+(bar.width()*(value/max) as f32).max(2.)),5,ink);
                    }
                    let text=format!("{} bb",bb(value));
                    right(ui,pos2(r.right()-14.,y),&text,16.,ink);
                    readout(ui,area,("retry cost",i),||format!("{label}. {text}."));
                }
                let note="Only original losses over 0.01 bb are included. Your first score stays the same.";
                let note2="You’ve seen these hands before. Try a fresh set to practise the idea.";
                label(ui,at(200.),note,14.,MUTED);
                label(ui,at(222.),note2,14.,MUTED);
                readout(ui,rect(r.left(),r.top()+185.,r.width(),52.),"repeat scope",||format!("{note} {note2}"));
                if button(ui,rect(r.right()-170.,r.bottom()-37.,170.,37.),back,Some(MINT)) && !repeating(ui){ui.close();}
                ui.memory_mut(|m|m.request_focus(ui.make_persistent_id(back)));
            });
        modal.should_close()
    }
}

impl Browse {
    pub(in super::super) fn repeat_progress(&self) -> Option<(usize, usize)> {
        if let View::Repeating(set) = &self.view {
            Some((set.done + 1, set.total()))
        } else {
            None
        }
    }

    pub(in super::super) fn advance_repeat(&mut self, loss: Option<f32>) -> Option<usize> {
        let View::Repeating(set) = &mut self.view else {
            return None;
        };
        let Some(loss) = loss else {
            self.view = View::Returning(RETRY_MISSES);
            return None;
        };
        set.after += f64::from(loss);
        set.close += usize::from(loss <= CLOSE);
        set.done += 1;
        set.current()
    }
}
