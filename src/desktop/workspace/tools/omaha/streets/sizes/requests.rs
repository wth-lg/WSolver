use super::{SIZES, Study, menus, percentages};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use wsolver::equity::omaha::postflop::sizing::MAX_REQUESTS;

pub(super) struct Editor {
    input: String,
    focus: bool,
}

fn display(sizes: &[u8]) -> String {
    sizes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse(text: &str) -> Result<Vec<u8>, &'static str> {
    if text.len() > 96 || text.trim().is_empty() {
        return Err("Use a short list of 1 to 8 percentages, like 33, 50, 75.");
    }
    let mut sizes = Vec::with_capacity(MAX_REQUESTS);
    for group in text.split(',') {
        if group.trim().is_empty() {
            return Err("A size is missing between commas or at the end of the list.");
        }
        for field in group.split_whitespace() {
            if sizes.len() == MAX_REQUESTS {
                return Err(
                    "Test up to eight sizes at a time. The current bet is included automatically.",
                );
            }
            let digits = field.strip_suffix('%').unwrap_or(field);
            let Some(n) = digits.parse::<u8>().ok().filter(|n| {
                (1..=100).contains(n) && digits.as_bytes().iter().all(u8::is_ascii_digit)
            }) else {
                return Err("Use whole percentages from 1 to 100. A check is already included.");
            };
            sizes.push(n);
        }
    }
    Ok(sizes)
}

impl Study {
    pub(super) fn edit(&mut self, ui: &Ui, r: Rect) {
        if self.job.is_none() && button(ui, r, "Test sizes", None) {
            self.editor = Some(Editor {
                input: display(&self.sizes),
                focus: true,
            });
            ui.ctx().request_discard("Choose sizes");
        }
    }

    pub(super) fn dialog(&mut self, ui: &mut Ui) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        ui.disable();
        let shown=Modal::new(Id::unique("Test Omaha opening sizes"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(180))
            .show(ui.ctx(),|ui|{
                let (_,r)=ui.allocate_space(vec2(514.,300.));
                let p=|y| r.min+vec2(0.,y);
                let title="Test opening sizes";
                let help=if self.all{"Enter percentages separated by commas or spaces. Your current bets are included. Test every combination of up to four distinct prices, plus check only."}else{"Enter up to eight percentages with commas or spaces. We test each bet separately, plus check only and your original game with all its sizes."};
                heading(ui,p(13.),title,22.,TEXT);
                paragraph(ui,r.with_min_y(p(43.).y),help,MUTED);
                readout(ui,r.with_max_y(p(105.).y),"help",||format!("{title}. {help}"));
                let field="Test sizes, percent of pot";
                if editor.focus && !ui.is_sizing_pass() {
                    ui.memory_mut(|m|m.request_focus(ui.make_persistent_id(field)));
                    editor.focus=false;
                }
                let enter=ui.memory(|m| m.has_focus(ui.make_persistent_id(field))) && ui.input(|i|i.key_pressed(Key::Enter));
                fields::named_input(ui,rect(r.left(),p(113.).y,r.width(),40.),field,field,&mut editor.input,false);
                let accepted=parse(&editor.input).and_then(|sizes| {
                    let plan=menus::plan(&self.spot,self.seat,&sizes,self.all)?;
                    if plan.candidates().len()==1 {
                        return Err("No bet reaches the minimum. Try larger percentages.");
                    }
                    Ok((sizes,plan))
                });
                let (preview,ink)=match &accepted {
                    Ok((_,plan)) if self.all || plan.candidates()[plan.current()].amounts.len()>1 => {
                        let prices=plan.candidates().iter().filter(|c|c.amounts.len()==1).map(|c|c.chips.to_string()).collect::<Vec<_>>().join(", ");
                        let mut line=if self.all{format!("{} games   ·   All combinations and check only\nPrices in chips   ·   {prices}",plan.candidates().len())}else{format!("{} games   ·   Full menu and check only\nIndividual bets in chips   ·   {prices}",plan.candidates().len())};
                        if !plan.omitted().is_empty() {
                            line+=&format!("\nToo small to bet   ·   {}",percentages(plan.omitted()));
                        }
                        (line,MINT)
                    }
                    Ok((_,plan))=>{
                        let mut line=format!("{} games   ·   Check only and bets of {} chips",plan.candidates().len(),
                            plan.candidates()[1..].iter().map(|c|c.chips.to_string()).collect::<Vec<_>>().join(", "));
                        if !plan.omitted().is_empty() {
                            line+=&format!("\nToo small to bet   ·   {}",percentages(plan.omitted()));
                        }
                        (line,MINT)
                    }
                    Err(msg)=>(msg.to_string(),GOLD),
                };
                let bounds=r.with_min_y(p(170.).y).with_max_y(p(246.).y);
                paragraph(ui,bounds,&preview,ink);
                readout(ui,bounds,"preview",||preview.clone());
                let y=r.bottom()-40.;
                if button(ui,rect(r.left(),y,129.,40.),"Use defaults",None) {
                    editor.input=if self.all {display(&menus::defaults(&self.spot,self.seat))}else{display(&SIZES)};
                    editor.focus=true;
                    ui.ctx().request_discard("Show default sizes");
                    return None;
                }
                if button(ui,rect(r.right()-241.,y,102.,40.),"Cancel",None) {
                    ui.close();
                    return None;
                }
                if (button(ui,rect(r.right()-128.,y,128.,40.),"Apply sizes",Some(MINT)) || enter)
                    && !super::super::practice::repeated(ui) {
                    return accepted.ok();
                }
                None
            });
        if !shown.should_close() && shown.inner.is_none() {
            return;
        }
        if let Some((sizes, plan)) = shown.inner
            && sizes != self.sizes
        {
            self.summary = None;
            self.result = None;
            self.transfer_error = None;
            self.plan = Ok(plan);
            self.sizes = sizes;
        }
        self.editor = None;
        ui.ctx().request_discard("Return to bet comparison");
    }
}
