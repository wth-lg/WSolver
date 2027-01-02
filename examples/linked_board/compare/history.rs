use super::{ALL, Algorithm, HALF, Hs15, LINEAR, PC, PD, Series, Stock};
const COST: &[&str] = &[
    "As9d5hTc2s",
    "QcJs8hAc4s",
    "8c7c6c4h5d",
    "4h4d4c7sJd",
    "9s8s3c7h2h",
    "Kh7d3s3hJc",
    "Th6h2s9c5h",
    "AdAh4d5sTd",
    "5h7c8s3c2d",
];
const CONFIRM: &[&str] = &[
    "Ac9c4d8s6d",
    "QdQc9cAh8s",
    "KcJsTc5cTs",
    "7d5d3d9hJh",
    "4c4s4h5c2s",
    "QcTs6h3sKh",
    "8d7h6s5dJc",
    "AsTd7sJd5d",
    "3h2s8hJs7d",
];
const QUICK: &[&str] = &[
    "Jc7s4d2h8h",
    "KsKdJd7s8s",
    "Qd8d5dTh9d",
    "AcTc2s4c3s",
    "6s6d6cQd3s",
    "KhQsTdTsAc",
    "4h3h2sAcAd",
    "9h8h3cJc8s",
    "5s5h2c2d9c",
];
const MATCHED: &[&str] = &[
    "Qs8h3c4sJd",
    "QhQc3s2d8s",
    "Ks9s6h5sTs",
    "Ah3h2h4cKc",
    "7s7h7dAcKd",
    "JcTh9c3d2s",
    "9h4c3d8cJs",
    "8s5h4d4c7h",
    "KcQd3hJcTc",
    "2d2cJcKcQc",
    "Kh3d4sTh7s",
    "Tc8d9dQs2c",
    "4h5h6h8d9c",
    "TdTh5dKsAs",
    "Qc9h4h9cJc",
    "KdQhTsAcJc",
    "AsAd8h7dTc",
    "3c3h3s9c9d",
];
const FIVE: &[Algorithm] = &[LINEAR, Stock, PC, PD, HALF];
const FOUR: &[Algorithm] = &[LINEAR, Stock, PD, HALF];

impl Series {
    pub(super) fn cost(&self) -> bool {
        matches!(self.name.as_str(), "cost-bet" | "cost-check")
    }

    pub(super) fn later(&mut self) -> Result<(), String> {
        let n = self.seats;
        self.bet = self.name.ends_with("-bet");
        self.first = 4;
        self.budgets = if n == 3 { &[256] } else { &[1024] };
        self.checks = 4096;
        self.rules = FOUR;
        match self.name.as_str(){
            "standard"=>{
                self.boards=&MATCHED[9..];
                self.first=3;
                self.start=1_040_000_000;
                self.rules=FIVE;
                self.turn=if n==3{PD}else{HALF};
            }
            "first-bet"=>{
                self.boards=&MATCHED[..9];
                self.start=490_000_000;
                if n!=3{self.turn=Stock;}
            }
            "matched-bet"|"matched-check"=>{
                self.boards=MATCHED;
                self.stride=1;
                self.start=272_000_000;
                if !self.bet&&n!=3{self.turn=Stock;}
            }
            "quick-bet"|"quick-check"=>{
                self.boards=QUICK;
                self.first=if self.bet{4}else{3};
                self.start=828_000_000;
                self.budgets=if n==3{&[32]}else{&[128]};
                self.turn=if n==3{PD}else{LINEAR};
                self.rules=if n==3{ALL}else{FIVE};
                self.checks=1024;
            }
            "confirm-bet"|"confirm-check"=>{
                self.boards=CONFIRM;
                self.repeats=2;
                self.stride=17;
                self.start=1_456_000_000;
                self.budgets=if n==3{&[32]}else{&[128]};
                self.turn=if n==3{PD}else{LINEAR};
                self.rules=if n==3{&[Hs15,PD,HALF]}else{&[LINEAR,PD,HALF]};
                self.checks=2048;
            }
            "cost-bet"|"cost-check"=>{
                self.boards=COST;
                self.first=5;
                self.repeats=2;
                self.stride=17;
                self.start=1_656_000_000;
                self.budgets=&[128];
                self.rules=&[LINEAR,HALF,LINEAR,PD];
                self.checks=2048;
            }
            _=>return Err("Choose sample, initial, following, standard, first-bet, matched-check, matched-bet, quick-check, quick-bet, confirm-check, confirm-bet, cost-check or cost-bet.".into()),
        }
        Ok(())
    }
}
