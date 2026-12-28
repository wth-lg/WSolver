//! Price the same public decision on every physical river in one job.
use std::sync::atomic::AtomicBool;
use wsolver::{ThreeSpot, postflop::update::Schedule, three::*};

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) struct Settings {
    pub long: bool,
    pub plus: bool,
}

pub(super) struct Book {
    pub board: [Card; 4],
    pub kings: [Card; 2],
    pub values: [Values; 3],
    pub rivers: Vec<Result<River, &'static str>>,
    pub main: f32,
    pub side: f32,
    pub called: f32,
    pub returned: f32,
}

pub(super) struct River {
    pub chance: f64,
    pub prices: Prices,
    pub call: f32,
}

impl Settings {
    pub(super) fn solve(self, stop: &AtomicBool) -> Result<Book, String> {
        let spot: ThreeSpot = wsolver::from_json(
            br#"{
            "board":"As 7d 5c 2h", "ranges":["JsJh,QhQd","AhAd","KcKd"],
            "pot":12, "stacks":[16,3,16], "raise_cap":0,
            "turn":{"bet":[50],"allin":false}, "river":{"bet":[50],"allin":false},
            "threads":1, "target_exploitability":0, "max_iterations":128, "max_memory_mb":8
        }"#,
        )?;
        let rounds = if self.long { 128 } else { 1 };
        let method = if self.plus {
            Schedule::DcfrPlus
        } else {
            Schedule::Stock
        };
        let game = Game::new(&spot, stop)?;
        game.training_quote(rounds)?;
        let trained = game.train(rounds, method, stop, |_| {})?;
        let p = &trained.profile;
        let act = |seat, kind, amount| Step::Act {
            seat,
            action: Action { kind, amount },
        };
        let mut line = vec![
            act(0, Kind::Bet, 6.),
            act(1, Kind::Call, 3.),
            act(2, Kind::Call, 6.),
        ];
        let turn = p.inspect(&line, stop)?;
        let chances = turn.rivers.ok_or("This turn line has no support.")?;
        let board = turn.board;
        let kings = [parse_card("Kc")?, parse_card("Kd")?];
        let [main, side] = turn.layers.as_slice() else {
            return Err("Expected a main pot and side pot.".into());
        };
        let mut book = Book {
            board,
            kings,
            main: main.amount,
            side: side.amount,
            values: trained.values,
            rivers: Vec::with_capacity(52),
            called: 0.,
            returned: 0.,
        };
        for (i, chance) in chances.into_iter().enumerate() {
            let card = i as Card;
            if chance == 0. {
                book.rivers.push(Err(if board.contains(&card) {
                    "Already on the board"
                } else if kings.contains(&card) {
                    "In your hand"
                } else {
                    "Blocked by the other seats"
                }));
                continue;
            }
            line.truncate(3);
            line.extend([Step::River(card), act(0, Kind::AllIn, 10.)]);
            let state = p.inspect(&line, stop)?;
            let Some(prices) = p.price(&line, kings, stop)? else {
                book.rivers.push(Err("No shove with this river"));
                continue;
            };
            if !matches!(prices.actions.as_slice(), [a, b] if a.action.kind == Kind::Fold && b.action.kind == Kind::Call)
            {
                return Err("Expected fold or call facing the shove.".into());
            }
            let call = state.cost(1).ok_or("Missing river call.")?;
            // Both exits have the same funding on every supported river.
            if book.called == 0. {
                line.push(act(2, Kind::Fold, 0.));
                book.returned = p
                    .inspect(&line, stop)?
                    .uncalled()
                    .ok_or("Missing uncalled bet.")?
                    .1;
                line.pop();
                line.push(act(2, Kind::Call, call));
                book.called = p
                    .inspect(&line, stop)?
                    .layers
                    .get(1)
                    .ok_or("Missing side pot.")?
                    .amount;
            }
            book.rivers.push(Ok(River {
                chance,
                prices,
                call,
            }));
        }
        Ok(book)
    }
}
