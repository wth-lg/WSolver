//! Built-in destinations only. Opening a task never starts a solve.
use super::library::cash::Start as CashStart;
use super::{Page, Tool, home::Topic};

#[derive(Clone, Copy)]
pub(super) enum Destination {
    Tab(Page),
    Lesson(Topic),
    BoardReport,
    Personal,
    Five,
    WhatIf,
    OpeningRate,
    PlayerReads,
    Flops,
    Saved,
    #[cfg(target_os = "macos")]
    Progress,
    Cash(CashStart),
    CfrMethods {
        long: bool,
    },
    TournamentList,
    OmahaSetups,
    OmahaSizes,
    OmahaMenu,
    OmahaLocks,
    OmahaGroups,
    OmahaCall {
        practice: bool,
    },
    AllIn,
    RiverLesson,
    AccuracyLesson,
    SizingLesson,
    RaiseSizes,
    Calculator(Tool),
}

impl Destination {
    pub(super) fn page(self) -> Page {
        match self {
            Self::Tab(page) => page,
            Self::BoardReport => Page::Review,
            Self::Lesson(_) => Page::Home,
            Self::Personal | Self::Five => Page::Practice,
            #[cfg(target_os = "macos")]
            Self::Progress => Page::Study,
            Self::WhatIf | Self::OpeningRate => Page::Study,
            Self::PlayerReads | Self::Flops | Self::Saved | Self::Cash(_) => Page::Library,
            Self::OmahaCall { .. } => Page::Equity,
            Self::Calculator(_)
            | Self::AccuracyLesson
            | Self::RaiseSizes
            | Self::SizingLesson
            | Self::RiverLesson
            | Self::AllIn
            | Self::OmahaGroups
            | Self::OmahaSizes
            | Self::OmahaMenu
            | Self::OmahaLocks
            | Self::OmahaSetups
            | Self::CfrMethods { .. }
            | Self::TournamentList => Page::Tools,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Task {
    pub title: &'static str,
    pub hint: &'static str,
    pub destination: Destination,
    terms: &'static str,
}

const fn task(
    destination: Destination,
    title: &'static str,
    hint: &'static str,
    terms: &'static str,
) -> Task {
    Task {
        title,
        hint,
        terms,
        destination,
    }
}

use Destination::{Calculator, Flops, Lesson, Saved, Tab};

// The first few entries double as starting points for a new player.
pub(super) const TASKS: &[Task] = &[
    task(
        Lesson(Topic::River),
        Topic::River.lesson().title,
        "Play the river with two queens and learn when a call breaks even.",
        "call calling price pot odds bluffing catcher queens lessons beginner guided river",
    ),
    task(
        Tab(Page::Study),
        "Study",
        "Set up a spot or return to your current decision.",
        "solve solver strategy postflop hand ev spot setup",
    ),
    task(
        Tab(Page::Practice),
        "Practice",
        "Try a decision from Study or choose Play hand.",
        "trainer train training quiz drills play hand retry history",
    ),
    task(
        Destination::Five,
        "Five quick hands",
        "Mix decisions from this street in Study, then review your moves.",
        "practice drill drills 5 hands questions retry misses trainer score ev loss recap",
    ),
    task(
        Destination::Personal,
        "Personal drills",
        "Resume river questions you kept from Study on this Mac.",
        "saved hands retry misses private practice sets custom training",
    ),
    task(
        Tab(Page::Review),
        "Review",
        "Replay a sample or choose Import hands for your own history.",
        "reviewing hand hands import replay history pokerstars pokercraft grade session",
    ),
    task(
        Destination::BoardReport,
        "Board report",
        "Group decisions in your Review hands by the board you saw.",
        "review session decision patterns texture suits losses graded high cards filters hand history",
    ),
    task(
        Tab(Page::Equity),
        "Equity",
        "Check win and tie chances for two hands or several ranges.",
        "odds chance win calculator multiway hold em holdem omaha plo preflop",
    ),
    task(
        Destination::WhatIf,
        "What if?",
        "Preview a mix or set a lock for the selected Study hand.",
        "lock locks locking preview mix whatif river change strategy",
    ),
    task(
        Tab(Page::Study),
        "Compare ranges",
        "At a solved decision, choose Compare ranges for the equity graph.",
        "range comparison equity graph curves blockers",
    ),
    task(
        Tab(Page::Study),
        "Bet sizes",
        "Choose Advanced sizes in the setup to edit bets and raises.",
        "sizing bets size raise raises advanced",
    ),
    task(
        Destination::OpeningRate,
        "Overall rate · Bet or check",
        "Choose a frequency for the opening move. Let each hand adapt.",
        "frequency locking lock half the time 50 percent range across all hands start opening action how often what if",
    ),
    task(
        Tab(Page::Study),
        "Hand groups",
        "At a solved decision, choose Hand groups to compare action mixes.",
        "draws made hands pairs sets breakdown",
    ),
    task(
        Lesson(Topic::Turn),
        Topic::Turn.lesson().title,
        "Count the river cards that put you ahead.",
        "guided lessons beginner turn draw straight",
    ),
    task(
        Lesson(Topic::Flop),
        Topic::Flop.lesson().title,
        "Count the cards that make a straight or a flush on the turn.",
        "guided lessons beginner flop outs straight flush",
    ),
    task(
        Tab(Page::Library),
        "Library",
        "Browse guided spots and saved setups.",
        "guides guided spots saved setups lessons examples draw",
    ),
    task(
        Destination::PlayerReads,
        "Player reads",
        "Try four Hold’em spots. Change one hand or a whole class in What if?",
        "holdem locks suit memory ace king suited what if experiment nodelock bluff study overall rate frequency example",
    ),
    task(
        Saved,
        "Saved solutions",
        "Find solved spots you saved on this Mac.",
        "results library reopen stored reports",
    ),
    #[cfg(target_os = "macos")]
    task(
        Destination::Progress,
        "Saved progress",
        "Review a live study before resuming training on this Mac.",
        "resume live studies study stock training checkpoint continue paused reopen solver",
    ),
    task(
        Destination::Cash(CashStart::Gallery),
        "Ready cash",
        "Explore saved heads-up and six-handed starts in big blinds.",
        "cash library gallery button blind saved 20 bb 100 bb heads up six handed",
    ),
    task(
        Destination::Cash(CashStart::Report),
        "Compare cash flops",
        "Compare a decision on saved boards, then filter by texture or cards.",
        "flop reports aggregate aggregation filters textures frequency weights saved boards rainbow",
    ),
    task(
        Destination::Cash(CashStart::Practice),
        "Practice cash decisions",
        "Choose a seat and try five hands on saved flops.",
        "cash practice a line trainer train drill quiz decision button blind bet call check fold five hands board flop 20 100 bb",
    ),
    task(
        Flops,
        "Flop reports",
        "Browse boards and compare a selection of flops.",
        "library boards textures filters compare flops",
    ),
    task(
        Calculator(Tool::Tournament),
        "Tournament ICM",
        "See how stacks and payouts change the risk of going all in.",
        "risk prize equity prizes bubble factor payouts stacks",
    ),
    task(
        Destination::TournamentList,
        "Tournament list",
        "Import prizes or chip stacks and check the amounts in Exact ICM.",
        if cfg!(target_os = "macos") {
            "paste payouts prizes pool stacks chips amounts image png jpeg screenshot crop photo ocr table icm import"
        } else {
            "paste payouts prizes pool stacks chips amounts table icm import"
        },
    ),
    task(
        Calculator(Tool::Preflop),
        "Preflop",
        "Study a heads-up raise, shove and call before the flop.",
        "heads up open jam shove raise blinds",
    ),
    task(
        Calculator(Tool::HeadsUp),
        "Heads-up charts",
        "Pick a stack to calculate Hold’em preflop mixes and action values.",
        "heads up hu holdem preflop chart range limp button blinds all in",
    ),
    task(
        Calculator(Tool::Shove),
        "Push / fold",
        "Compare a shove and a call in chips or tournament prizes.",
        "pushfold jam shove tournament icm",
    ),
    task(
        Calculator(Tool::Table),
        "Table",
        "Explore preflop or All streets with two to six seats in chips.",
        "preflop tournament bubble side pots two three six seats all streets multiway",
    ),
    task(
        Calculator(Tool::Limps),
        "Limp pots",
        "Walk six seats. Check for free or raise over five limps.",
        "limpers overlimp raising isolation iso small big blind calls tree 6max checkdown cash preflop",
    ),
    task(
        Destination::RaiseSizes,
        "Preflop raise sizes",
        "Set one or two opening amounts for six seats. Check what each blind adds.",
        "raise sizes open raise to opening compare size bet cash 6max 2.5 5 bb multiway custom totals overlimp small big blind isolation iso",
    ),
    task(
        Calculator(Tool::FlopDrill),
        "Play a flop",
        "Play as the big blind with king–queen. Review each decision on new deals.",
        "flop practice play drill after call check cash six player table 23 bb queen high",
    ),
    task(
        Calculator(Tool::ThroughDrill),
        "Play to river",
        "Keep your cards from flop to river. Review the moves on each street.",
        "play full hand river turn cash practice trainer through streets 23 bb hold em deal action history",
    ),
    task(
        Calculator(Tool::CallDrill),
        "Call or fold?",
        "Face the same bet with five different hands. See what each choice costs.",
        "practice here drill call or fold pot odds cash 6max big blind half pot five hands quick quiz",
    ),
    task(
        Calculator(Tool::JointStudy),
        "Turn and river",
        "See how a future bet changes the turn. Follow bets or try five hands.",
        "two streets 2 joint turn river report compare future bets dcfr",
    ),
    task(
        Calculator(Tool::SavedDrills),
        "Saved drills",
        "Continue a postflop drill, replay the same hands or try fresh cards.",
        "practice library manage saved drills replay again new hands resume collection postflop rename copy delete bookmark",
    ),
    task(
        Calculator(Tool::FlopLab),
        "Flop lab",
        "Choose a pot and check the cost of a three-street game.",
        "flop lab solve all three streets texas holdem card removal hand ranges",
    ),
    task(
        Calculator(Tool::TurnLab),
        "Turn lab",
        "Try top pair in two pots. Solve the turn and every river.",
        "turn lab joint solve both 4bet 4-bet small pot top pair",
    ),
    task(
        Calculator(Tool::Deep),
        "Deep preflop",
        "Face a 4-bet. Follow the chips and try each reply.",
        "deep preflop four bet 4bet 4-bet 5bet five",
    ),
    task(
        Calculator(Tool::ThreeBets),
        "3-bet pots",
        "Face a raise and a call in the big blind. Try a squeeze.",
        "3bet 3 bet three bet reraise re-raise squeeze cold call cutoff button six seats preflop",
    ),
    task(
        Calculator(Tool::Defend),
        "Defend the big blind",
        "Face a button raise to 2.5 bb in a six-handed game. Measure each hand.",
        "defend bb big blind btn button call fold price six seat 6max preflop cash",
    ),
    task(
        Calculator(Tool::Late),
        "Button & blinds",
        "Study 100 bb cash after three folds. Train three seats through the flop.",
        "six seats six handed cash range chart strategy preflop small big blind btn sb bb 6max late position",
    ),
    task(
        Calculator(Tool::Cash),
        "Cash games",
        "Try Quick river or choose From Study to compare hands with and without rake.",
        "cash river rake fee heads up compact flop turn copy study",
    ),
    task(
        Calculator(Tool::Three),
        "Three-way",
        "Explore turn and river decisions with three players.",
        "3 way threeway players seats multiway postflop",
    ),
    task(
        Calculator(Tool::ThreeStudy),
        "Three-way study",
        "Solve a three-player hand from the flop, turn or river.",
        "threeway 3 way players seats multiway postflop raises side pots pdcfr",
    ),
    task(
        Destination::AllIn,
        "All-in lesson",
        "Compare the same hand on the flop and turn. Choose when to solve.",
        "allin all in lesson shove jam three way threeway 3 players multiway compare two boards flop turn straight king jack hand pdcfr",
    ),
    task(
        Destination::RiverLesson,
        "River lesson",
        "Guess how a 9 bb bet changes the chance of a club. Solve when ready.",
        "clubs conditional odds probability likely after betting changes chances clue suit hidden rivers turn predict three way threeway 3 players multiway pdcfr 9 bb",
    ),
    task(
        Destination::SizingLesson,
        "Sizing lesson",
        "Pick one bet for a river hand. Compare the same spot with and without raises.",
        "which bet size keep one should pick simpler few fewer single wager reduce simplify 3 bb threeway 3 way 3 players three way multiway bets raise raises allin all in river guess predict local compare",
    ),
    task(
        Destination::AccuracyLesson,
        "Accuracy lesson",
        "Predict how two methods play pocket queens on the same river.",
        "accuracy goal target compare CFR PDCFR PCFR QQ queens pocket frequency shift agreement disagreement three way river prediction",
    ),
    task(
        Destination::OmahaCall { practice: true },
        "Practice Omaha calls",
        "Choose call or fold on the river before seeing your hand’s value.",
        "try blind test quiz training drills plo plo4 four cards pot odds betting river fold blockers",
    ),
    task(
        Destination::OmahaCall { practice: false },
        "Price an Omaha call",
        "See which four-card hands can call against a betting range.",
        "river odds pot price call calling blockers ranges equity plo plo4 four cards comparison chips ev",
    ),
    task(
        Calculator(Tool::Omaha),
        "Omaha explorer",
        "Play both seats and deal cards from the flop or turn.",
        "omaha plo plo4 pot limit four cards flop turn river raise explore streets multistreet postflop",
    ),
    task(
        Destination::OmahaGroups,
        "Omaha groups",
        "Solve a turn example here and practice hands with a flush draw.",
        "omaha plo plo4 groups group range mix hand breakdown draws blockers cards pairs combo turn practice",
    ),
    task(
        Destination::OmahaSizes,
        "Compare Omaha sizes",
        "Try one river bet at a time against a pair of queens.",
        "omaha sizes sizing opening plo plo4 bet bets compare dynamic pot half bluff chips river ranges test",
    ),
    task(
        Destination::OmahaMenu,
        "Omaha bet menu",
        "Try half pot and full pot together. Which bet do aces prefer?",
        "omaha plo plo4 menu multi multiple two bets together river opening half pot aces kings",
    ),
    task(
        Destination::OmahaLocks,
        "Omaha locks",
        "Choose how often a missed draw bluffs. Will queens call?",
        "omaha plo plo4 locks nodelock nodelocking node lock hand what if bluff queens bet adjust",
    ),
    task(
        Destination::OmahaSetups,
        "Omaha setups",
        "Open, paste or save a cash game with four-card ranges.",
        "omaha plo plo4 setup setups saved game open custom ranges edit library paste copy import export",
    ),
    task(
        Calculator(Tool::OmahaLesson),
        "Try Omaha",
        "Pick two private cards and three from the board, then decide who wins.",
        "lesson beginner showdown quiz plo plo4 four cards two card rule 2 3 flush split pot tie best five",
    ),
    task(
        Calculator(Tool::OmahaPreflop),
        "Omaha preflop",
        "Fold or call a shove against two different ranges.",
        "plo plo4 all in allin shove button call fold chips pot odds four cards",
    ),
    task(
        Calculator(Tool::OmahaRiver),
        "Omaha river",
        "Edit a quick heads-up river game with four hole cards each.",
        "plo plo4 four cards quick editable",
    ),
    task(
        Calculator(Tool::Lab),
        "Solver lab",
        "Compare training schedules for a heads-up opening strategy.",
        "compact schedules speed benchmark",
    ),
    task(
        Destination::CfrMethods { long: false },
        "Compare CFR methods",
        "See all nine learning methods in Solver lab. Choose when to start.",
        "all 9 nine speed learning algorithms counterfactual regret minimization benchmark accuracy time memory gap convergence stock hs cfr dcfr pcfr pdcfr half chart",
    ),
    task(
        Destination::CfrMethods { long: true },
        "WOP-CFR long trial",
        "Compare two methods. Try Paired river or use your own setup.",
        "wop cfr long trial delayed average burn in 500 501 paired river solver lab stock compare methods",
    ),
    task(
        Tab(Page::Tools),
        "Tools",
        "Return to your last tool and its settings.",
        "calculators",
    ),
    task(
        Tab(Page::Home),
        "Home",
        "See the first lesson and the status of your current study.",
        "start welcome",
    ),
];

pub(super) fn search(query: &str) -> Vec<&'static Task> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return TASKS.iter().collect();
    }
    const FILLER: &[&str] = &[
        "", "a", "an", "the", "what", "should", "i", "my", "can", "how", "do", "to", "is", "for",
    ];
    let words = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !FILLER.contains(s))
        .collect::<Vec<_>>();
    if words.is_empty() {
        return Vec::new();
    }
    let mut matches = Vec::new();
    for task in TASKS {
        let title = task.title.to_lowercase();
        let starts = |text: &str, word: &str| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|part| part.starts_with(word))
        };
        let mut score = 0;
        if words.iter().all(|word| {
            if starts(&title, word) {
                score += 1;
                true
            } else {
                starts(task.terms, word)
            }
        }) {
            matches.push((title == query, score, task.terms.starts_with(&query), task));
        }
    }
    matches.sort_by_key(|&(exact, score, prefix, _)| std::cmp::Reverse((exact, score, prefix)));
    matches.into_iter().map(|(_, _, _, task)| task).collect()
}
