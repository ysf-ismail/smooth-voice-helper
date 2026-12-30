//! The round, with a window that is made up and a helper that says what it was told to say. Nothing is on the screen.
use super::*;
use smooth_core::pilot::list::HIDDEN;
use smooth_core::pilot::Kind;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const CARD: &str = "4111 1111 1111 1111";

type Hook = Box<dyn FnMut(&mut Fake)>;
/// `on_..`: what happens at that moment.
#[derive(Default)]
struct Fake {
    window: Look,
    shut: bool,
    answers: VecDeque<String>,
    replies: VecDeque<Reply>,
    gone: Cell<bool>,
    told: RefCell<Vec<String>>,
    asked: Vec<(String, bool)>,
    acted: Vec<String>,
    looks: usize,
    pictures: usize,
    colour: u8,
    /// Windows says that something else lies there.
    else_there: bool,
    aims: Vec<Aim>,
    /// What comes of the next actions, if not that they are done.
    dids: VecDeque<Did>,
    /// He does not let go of the mouse.
    busy: bool,
    /// Whether he has touched it since the last time, for each time that this is asked.
    his: VecDeque<bool>,
    forgotten: usize,
    waited_for_him: usize,
    /// What got the keyboard back.
    given: Vec<Vec<i32>>,
    /// It does not take it.
    keeps: bool,
    on_wait: Option<Hook>,
    on_look: Option<Hook>,
    on_picture: Option<Hook>,
    on_think: Option<Hook>,
    on_act: Option<Hook>,
}
impl Fake {
    fn run(&mut self, hook: impl Fn(&mut Fake) -> &mut Option<Hook>) {
        if let Some(mut h) = hook(self).take() {
            h(self);
            *hook(self) = Some(h);
        }
    }
}
impl World for Fake {
    fn on(&self) -> bool {
        !self.gone.get()
    }
    fn time(&self) -> Duration {
        Duration::ZERO
    }
    fn look(&mut self, _: bool) -> Result<(Look, u64), Blind> {
        self.looks += 1;
        self.run(|f| &mut f.on_look);
        if self.shut {
            return Err(Blind::Shut(Own::Closed));
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        format!("{:?}{:?}", self.window.things, self.window.dialogs).hash(&mut h);
        Ok((self.window.clone(), h.finish()))
    }
    fn picture(&mut self) -> Option<Picture> {
        self.run(|f| &mut f.on_picture);
        if self.shut {
            return None;
        }
        self.pictures += 1;
        Some(Picture { png: vec![1], px: Pixels { w: 100, h: 100, bgra: vec![self.colour; 40_000] } })
    }
    fn think(&mut self, line: &str, picture: Option<&Picture>) -> Result<String, Trouble> {
        self.asked.push((line.into(), picture.is_some()));
        self.run(|f| &mut f.on_think);
        self.answers.pop_front().ok_or(Trouble::Slow)
    }
    fn meant(&mut self, a: &Aim) -> bool {
        self.aims.push(a.clone());
        !self.else_there
    }
    fn act(&mut self, d: &Do, t: Option<&Thing>, real: bool, aims: &[Aim]) -> Did {
        // The click itself asks for it too, with what was judged.
        assert!(aims.len() == d.spots().len() && self.aims.ends_with(aims));
        self.acted.push(format!("{d:?} {}{}", t.map_or("", |t| &t.name), if real { " with the mouse" } else { "" }));
        self.run(|f| &mut f.on_act);
        self.dids.pop_front().unwrap_or(Did::Done)
    }
    fn calm(&mut self) -> bool {
        self.waited_for_him += 1;
        !self.busy
    }
    fn his(&mut self) -> bool {
        self.his.pop_front().unwrap_or(false)
    }
    fn same_sheet(&mut self, l: &Look) -> bool {
        self.window.book == l.book && self.window.dialogs == l.dialogs
    }
    fn gives_back(&mut self, t: &Thing) -> bool {
        self.given.push(t.id.clone());
        if !self.keeps {
            self.window.things.iter_mut().for_each(|x| x.focused = x.id == t.id);
        }
        !self.keeps
    }
    fn forget(&mut self) {
        self.forgotten += 1;
        self.his.clear();
    }
    fn tell(&self, what: Tell) {
        self.told.borrow_mut().push(match what {
            Tell::Step(t) => t,
            Tell::Ask(t, menu) => format!("ask{}: {t}", if menu { " beside the menu" } else { "" }),
            Tell::Choose(t, _) => format!("choose: {t}"),
            Tell::Open(t) => format!("open: {t}"),
            Tell::Yours => "yours".into(),
        });
    }
    fn wait(&mut self, _: Duration) -> Option<Reply> {
        self.run(|f| &mut f.on_wait);
        if self.gone.get() {
            return None;
        }
        self.replies.pop_front()
    }
    fn go_to(&mut self, g: &Goal) -> bool {
        g.window != 0
    }
}
fn hook(h: impl FnMut(&mut Fake) + 'static) -> Option<Hook> {
    Some(Box::new(h))
}
fn thing(id: i32, kind: Kind, name: &str) -> Thing {
    Thing { id: vec![id], kind, name: name.into(), ..Default::default() }
}
fn button(id: i32, name: &str) -> Thing {
    thing(id, Kind::Button, name)
}
fn fake(things: Vec<Thing>, answers: &[&str], replies: Vec<Reply>) -> Fake {
    let window = Look { program: "App".into(), exe: r"C:\x\app.exe".into(), title: "x".into(), place: (0, 0, 100, 100), things, ..Default::default() };
    Fake { window, answers: answers.iter().map(|a| a.to_string()).collect(), replies: replies.into(), ..Default::default() }
}
const NOW: Rules = Rules { limits: LIMITS, pictures: false, every_step: false, answer: Duration::ZERO };
const PICTURES: Rules = Rules { pictures: true, ..NOW };
fn flown(f: &mut Fake, r: &Rules) -> End {
    fly(f, Scope { said: "do it".into(), goal: "do it".into(), ..Default::default() }, r, false)
}
fn press(n: usize) -> String {
    format!(r#"{{"do":[{{"press":{n}}}],"why":"pressing it"}}"#)
}
const DONE: &str = r#"{"done":"There."}"#;
fn done() -> End {
    End::Done("There.".into())
}

#[test]
fn it_does_one_thing_and_looks_again() {
    let mut f = fake(vec![button(1, "Save"), button(2, "Bold")], &[&press(1), DONE], vec![]);
    f.on_act = hook(|f| f.window.things.push(thing(3, Kind::Text, "Saved")));
    assert_eq!(flown(&mut f, &NOW), done());
    assert_eq!(f.acted, ["Press(1) Save"]);
    assert_eq!(*f.told.borrow(), ["pressing it"]);
    assert!(f.asked[1].0.contains("Saved") && f.asked[1].0.contains(r#""then":"done""#), "{}", f.asked[1].0);
}
#[test]
fn a_yes_is_asked_for_and_waited_for() {
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes]);
    f.on_wait = hook(|f| assert!(f.acted.is_empty(), "not before he has said it"));
    assert_eq!(flown(&mut f, &NOW), done());
    assert_eq!(f.acted, ["Press(1) Delete"]);
    assert!(f.told.borrow().iter().any(|t| t.starts_with("ask: Press \u{201c}Delete\u{201d}")));
    // No, no answer, and one that is no yes.
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::No]);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 0));
    assert!(f.asked[1].0.contains("he said no"));
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::GoOn, Reply::Says("yes".into())]);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::NoAnswer, 0));
    // One yes is for one action.
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), &press(1), DONE], vec![Reply::Yes, Reply::No]);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
}
#[test]
fn his_own_yes_is_not_taken_for_his_work() {
    // The Enter of his yes was a moment ago: that is waited for, and he is asked neither for the mouse nor once more.
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes]);
    f.dids = [Did::Yours].into();
    assert_eq!((flown(&mut f, &NOW), f.acted.len(), f.waited_for_him), (done(), 2, 1));
    assert_eq!(f.told.borrow().iter().filter(|t| t.starts_with("ask") || *t == "yours").count(), 1);
    // It is judged anew then, and what is another one by now is not done.
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes]);
    f.dids = [Did::Yours].into();
    f.on_act = hook(|f| f.window.things[0].id = vec![7]);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
    // He goes on using it: he is told, and after that he is asked again.
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes, Reply::GoOn, Reply::No]);
    (f.dids, f.busy) = ([Did::Yours].into(), true);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
    assert_eq!(f.told.borrow().iter().filter(|t| t.starts_with("ask")).count(), 2);
    // Where a menu is open the question is told that it must not take the keyboard.
    let mut f = fake(vec![Thing { layer: 1, ..thing(1, Kind::MenuItem, "Delete") }], &[&press(1), DONE], vec![Reply::Yes]);
    f.window.dialogs = vec![String::new()];
    flown(&mut f, &NOW);
    assert!(f.told.borrow().iter().any(|t| t.starts_with("ask beside the menu: ")));
}
#[test]
fn what_changed_while_he_was_asked_is_not_done() {
    let changes: [fn(&mut Look); 5] = [
        |l| l.things[0].name = "Delete all".into(),
        |l| l.things[0].id = vec![9],
        |l| l.things.push(Thing { focused: true, ..thing(5, Kind::Edit, "x") }),
        |l| l.things.clear(),
        |l| l.dialogs.push("Something else".into()),
    ];
    for (i, c) in changes.into_iter().enumerate() {
        let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes]);
        f.on_wait = hook(move |f| c(&mut f.window));
        assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 0), "{i}");
    }
}
#[test]
fn a_number_is_for_the_thing_it_stood_for() {
    // While the helper thinks another one takes its place.
    let mut f = fake(vec![button(1, "Save"), button(2, "Copy")], &[&press(1), DONE], vec![]);
    f.on_think = hook(|f| {
        if f.window.things[0].name == "Save" {
            f.window.things.swap(0, 1);
        }
    });
    assert_eq!(flown(&mut f, &NOW), done());
    assert_eq!(f.acted, ["Press(1) Save"], "it was found again");
    let mut f = fake(vec![button(1, "Save")], &[&press(1), DONE], vec![]);
    f.on_think = hook(|f| f.window.things[0].name = "Copy".into());
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 0));
}
#[test]
fn a_stop_is_final() {
    let stop = || hook(|f| f.gone.set(true));
    // While it thinks, while he is asked, and between the look and the action, also with his yes in hand.
    let mut f = Fake { on_think: stop(), ..fake(vec![button(1, "Save")], &[&press(1), DONE], vec![]) };
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::Stopped, 0));
    let mut f = Fake { on_wait: stop(), ..fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes]) };
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::Stopped, 0));
    // Four actions, and it is stopped in the first one.
    let four = r#"{"do":[{"press":1},{"press":2},{"press":1},{"press":2}],"why":"x"}"#;
    let mut f = Fake { on_act: stop(), ..fake(vec![button(1, "Bold"), button(2, "Copy")], &[four, DONE], vec![]) };
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::Stopped, 1));
}
#[test]
fn what_is_his_own_ends_it() {
    for (n, o) in [("Buy now", Own::Buys), ("Sign in", Own::SignsIn)] {
        let mut f = fake(vec![button(1, n)], &[&press(1), DONE], vec![Reply::Yes]);
        assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::Own(o), 0));
    }
    let mut f = fake(vec![button(1, "Save")], &[&press(1), DONE], vec![]);
    f.window.exe = "claude.exe".into();
    f.shut = true;
    assert_eq!((flown(&mut f, &NOW), f.asked.len()), (End::Own(Own::Closed), 0), "nothing of it goes out");
}
#[test]
fn a_dialog_ends_the_round() {
    let two = r#"{"do":[{"press":1},{"press":2}],"why":"x"}"#;
    let mut f = fake(vec![button(1, "Bold"), button(2, "Copy")], &[two, DONE], vec![]);
    f.on_act = hook(|f| f.window.dialogs.push("Really?".into()));
    assert_eq!(flown(&mut f, &NOW), done());
    assert_eq!(f.acted, ["Press(1) Bold"]);
    assert!(f.asked[1].0.contains("something else has opened"));
}
#[test]
fn it_ends_when_nothing_comes_of_it() {
    let p = press(1);
    let mut f = fake(vec![button(1, "Bold")], &[p.as_str(); 9], vec![]);
    assert_eq!(flown(&mut f, &NOW), End::Over(Over::Still));
    assert_eq!(f.acted, ["Press(1) Bold", "Press(1) Bold with the mouse", "Press(1) Bold with the mouse"]);
    assert!(f.asked[1].0.contains("nothing changed"));
    let mut f = fake(vec![button(1, "Bold")], &[p.as_str(); 60], vec![]);
    f.on_act = hook(|f| f.window.things.push(thing(f.acted.len() as i32 + 10, Kind::Text, "more")));
    assert_eq!((flown(&mut f, &NOW), f.asked.len()), (End::Over(Over::Rounds), 40));
    let mut f = fake(vec![], &["what?", r#"{"do":[{"fly":1}],"why":"x"}"#, DONE], vec![]);
    assert_eq!((flown(&mut f, &NOW), f.asked.len()), (End::Nonsense, 2));
}
#[test]
fn asked_before_every_step() {
    let mut f = fake(vec![button(1, "Bold")], &[&press(1), DONE], vec![Reply::No]);
    assert_eq!((flown(&mut f, &Rules { every_step: true, ..NOW }), f.acted.len()), (done(), 0));
}

// What goes out.

#[test]
fn the_name_of_what_was_pressed_is_masked() {
    let name = format!("Use {CARD}");
    let mut f = fake(vec![button(1, &name)], &[&press(1), DONE], vec![Reply::Yes]);
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
    assert!(f.asked.iter().all(|a| !a.0.contains("1111")) && f.asked[1].0.contains(&format!("Use {HIDDEN}")), "{}", f.asked[1].0);
    // The same for what was typed and what he answered.
    let long = format!(r#"{{"do":[{{"type":1,"text":"{} and"}}],"why":"x"}}"#, "y ".repeat(60));
    let ask = r#"{"ask":"Which one?","options":[]}"#;
    let mut f = fake(vec![Thing { lines: true, ..thing(1, Kind::Edit, "x") }], &[&long, ask, DONE], vec![Reply::Says(format!("the one with {CARD}"))]);
    assert_eq!(flown(&mut f, &NOW), done());
    assert!(f.asked.iter().all(|a| !a.0.contains("1111")) && f.asked[2].0.contains(HIDDEN), "{}", f.asked[2].0);
}
const MAY: &str = "ask: I can't read this window. May I look at a picture of it? It goes to Claude.";
#[test]
fn he_is_asked_before_the_first_picture() {
    let mut f = fake(vec![button(1, "Bold")], &[&press(1), DONE], vec![Reply::Yes]);
    f.on_act = hook(|f| f.window.things.push(thing(3, Kind::Text, "x")));
    f.on_wait = hook(|f| assert!(f.pictures == 0 && f.asked.is_empty()));
    assert_eq!(flown(&mut f, &PICTURES), done());
    assert_eq!(f.asked.iter().map(|a| a.1).collect::<Vec<_>>(), [true, true]);
    assert_eq!(f.told.borrow().iter().filter(|t| *t == MAY).count(), 1, "once for a program");
    // Another program in the same job is asked about anew.
    let mut f = fake(vec![button(1, "Bold")], &[&press(1), DONE], vec![Reply::Yes, Reply::No]);
    f.on_act = hook(|f| f.window.exe = "other.exe".into());
    assert_eq!(flown(&mut f, &PICTURES), done());
    assert_eq!(f.asked.iter().map(|a| a.1).collect::<Vec<_>>(), [true, false]);
    assert_eq!(f.told.borrow().iter().filter(|t| *t == MAY).count(), 2);
    // Switched off, or with enough to read, he is not even asked.
    let mut f = fake(vec![button(1, "Bold")], &[DONE], vec![]);
    assert_eq!((flown(&mut f, &NOW), f.pictures, f.told.borrow().len()), (done(), 0, 0));
    let mut f = fake((1..9).map(|i| button(i, "Bold")).collect(), &[DONE], vec![]);
    assert_eq!((flown(&mut f, &PICTURES), f.pictures, f.told.borrow().len()), (done(), 0, 0));
}
#[test]
fn a_no_to_the_picture_goes_on_without_one() {
    let mut f = fake(vec![button(1, "Bold")], &[&press(1), DONE], vec![Reply::No]);
    f.on_act = hook(|f| f.window.things.push(thing(3, Kind::Text, "x")));
    assert_eq!(flown(&mut f, &PICTURES), done());
    assert_eq!((f.pictures, f.acted.len()), (0, 1));
    assert!(f.asked.iter().all(|a| !a.1) && f.asked[0].0.contains("he said no, so there is none"));
    assert_eq!(f.told.borrow().iter().filter(|t| *t == MAY).count(), 1, "and he is not asked again");
    // No answer at all ends it.
    let mut f = fake(vec![button(1, "Bold")], &[DONE], vec![]);
    assert_eq!((flown(&mut f, &PICTURES), f.pictures, f.asked.len()), (End::NoAnswer, 0, 0));
}
#[test]
fn no_picture_beside_a_secret() {
    for t in [Thing { secret: true, ..thing(1, Kind::Edit, "x") }, thing(1, Kind::Edit, "PIN"), button(1, CARD), Thing { value: "482913".into(), ..thing(1, Kind::Edit, "Your code") }] {
        let mut f = fake(vec![t.clone()], &[DONE], vec![Reply::Yes]);
        assert_eq!((flown(&mut f, &PICTURES), f.pictures), (done(), 0), "{t:?}");
        assert!(!f.told.borrow().iter().any(|t| t == MAY), "there is nothing to ask");
        // It comes up only while he is asked, and while the picture is taken.
        let new = t.clone();
        let mut f = fake(vec![], &[DONE], vec![Reply::Yes]);
        f.on_wait = hook(move |f| f.window.things.push(new.clone()));
        assert_eq!((flown(&mut f, &PICTURES), f.pictures, f.asked[0].1), (done(), 0, false), "{t:?}");
        let mut f = fake(vec![], &[DONE], vec![Reply::Yes]);
        f.on_picture = hook(move |f| f.window.things.push(t.clone()));
        assert_eq!((flown(&mut f, &PICTURES), f.asked[0].1), (done(), false), "it was taken and is thrown away");
    }
}
#[test]
fn cells_of_excel_go_one_after_the_other() {
    let cell = |id: i32, name: &str| thing(id, Kind::Cell, name);
    let three = r#"{"do":[{"type":1,"text":"10"},{"type":2,"text":"20"},{"type":3,"text":"=A1+A2"}],"why":"x"}"#;
    let run = |exe: &str, answer: &str| {
        let mut f = fake(vec![cell(1, "A1"), cell(2, "A2"), cell(3, "A3")], &[answer, DONE], vec![]);
        f.window.exe = exe.into();
        let end = flown(&mut f, &NOW);
        (end, f.acted.len(), f.looks)
    };
    // The one at the beginning, one before the first of them, and the one after all of them.
    assert_eq!(run(r"C:\x\EXCEL.EXE", three), (done(), 3, 3));
    assert_eq!(run(r"C:\x\et.exe", three), (done(), 3, 5));
    // What is no cell is looked at anew.
    assert_eq!(run(r"C:\x\EXCEL.EXE", r#"{"do":[{"type":1,"text":"10"},{"press":2},{"type":3,"text":"5"}],"why":"x"}"#), (done(), 3, 5));
    // His hand between two of them, another sheet, or a dialog: it is looked at anew.
    for change in [0, 1, 2] {
        let mut f = fake(vec![cell(1, "A1"), cell(2, "A2"), cell(3, "A3")], &[three, DONE], vec![Reply::GoOn]);
        f.window.exe = r"C:\x\EXCEL.EXE".into();
        match change {
            // Asked once before each action.
            0 => f.his = [false, true].into(),
            1 => f.on_act = hook(|f| f.window.book = format!("{}x", f.window.book)),
            _ => f.on_act = hook(|f| f.window.dialogs = vec!["Really?".into()]),
        }
        assert_eq!(flown(&mut f, &NOW), done());
        assert_eq!((f.acted.len(), f.looks), [(3, 4), (3, 5), (1, 3)][change], "{change}");
    }
    // What cannot be judged as harmless is not carried along either.
    let mut f = fake(vec![cell(1, "A1"), Thing { value: "9".into(), ..cell(2, "A2") }], &[r#"{"do":[{"type":1,"text":"10"},{"type":2,"text":"20"}],"why":"x"}"#, DONE], vec![Reply::No]);
    f.window.exe = r"C:\x\EXCEL.EXE".into();
    assert_eq!((flown(&mut f, &NOW), f.acted.len(), told(&f, "ask")), (done(), 1, 1), "a filled cell");
}
#[test]
fn a_shut_window_that_comes_to_the_front() {
    // Before the look that comes right before the picture, and between that one and the picture.
    let mut f = Fake { on_wait: hook(|f| f.shut = true), ..fake(vec![], &[DONE], vec![Reply::Yes]) };
    assert_eq!((flown(&mut f, &PICTURES), f.pictures, f.asked.len()), (End::Own(Own::Closed), 0, 0));
    let mut f = Fake { on_picture: hook(|f| f.shut = true), ..fake(vec![], &[DONE], vec![Reply::Yes]) };
    assert_eq!((flown(&mut f, &PICTURES), f.pictures, f.asked.len()), (End::Own(Own::Closed), 0, 0));
}
#[test]
fn a_point_is_for_what_was_judged() {
    let point = r#"{"do":[{"point":[50,50],"what":"the ball"}],"why":"x"}"#;
    let there = |name: &str| vec![Thing { place: (40, 40, 60, 60), ..button(5, name) }];
    let mut f = fake(there("Ball"), &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), f.aims.last().unwrap().of.clone()), (done(), 1, vec![vec![5]]));
    assert!(f.told.borrow().iter().any(|t| t.contains("\u{201c}Ball\u{201d} (button)")));
    // Windows says that it is another one: he is not even asked, and it looks again.
    let mut f = fake(there("Ball"), &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    f.else_there = true;
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 0));
    assert!(f.asked[1].0.contains(ELSE) && !f.told.borrow().iter().any(|t| t.contains("Ball")));
    // It comes while he is asked, or another control does, of the same name.
    for change in [0, 1] {
        let mut f = fake(there("Ball"), &[point, DONE], vec![Reply::Yes, Reply::Yes]);
        f.on_wait = hook(move |f| {
            if f.replies.len() == 1 {
                match change {
                    0 => f.else_there = true,
                    _ => f.window.things[0].id = vec![6],
                }
            }
        });
        assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 0), "{change}");
    }
}
#[test]
fn a_point_is_for_the_picture_it_was_found_in() {
    let point = r#"{"do":[{"point":[50,50],"what":"the ball"}],"why":"x"}"#;
    let mut f = fake(vec![], &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 1));
    let mut f = fake(vec![], &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    f.on_think = hook(|f| f.colour = 7);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 0));
    assert!(f.asked[1].0.contains("the picture has changed"));
    // The second picture, which is only compared, is behind the same door: none is taken beside a secret, and one is thrown away.
    let pin = || Thing { secret: true, ..thing(4, Kind::Edit, "x") };
    let mut f = fake(vec![], &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    f.on_think = hook(move |f| f.window.things.push(pin()));
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), f.pictures), (done(), 0, 1));
    let mut f = fake(vec![], &[point, DONE], vec![Reply::Yes, Reply::Yes]);
    f.on_picture = hook(move |f| {
        if f.pictures == 1 {
            f.window.things.push(pin());
        }
    });
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), f.asked[1].1), (done(), 0, false));
}

// What the first real tests have shown.

/// Paint, with a canvas in the middle. What he is asked about first is the picture.
fn paint(title: &str, answers: &[&str], replies: Vec<Reply>) -> Fake {
    let tools = ["Pencil", "Oval", "Red", "Undo", "Save"].iter().zip(1..).map(|(n, i)| button(i, n)).collect();
    let mut f = fake(tools, answers, replies);
    f.window = Look { program: "Paint".into(), exe: r"C:\x\mspaint.exe".into(), title: title.into(), canvas: Some(Thing { place: (10, 10, 90, 90), id: vec![42, 7], ..Default::default() }), ..f.window };
    // Each line can be seen.
    f.on_act = hook(|f| f.colour += 1);
    f
}
const LINE: &str = r#"{"do":[{"drag":[30,30,60,60],"what":"the roof"}],"why":"x"}"#;
const EACH: &str = "ask: Draw";
#[test]
fn one_yes_draws_the_whole_picture() {
    let new = "Untitled - Paint";
    let mut f = paint(new, &[LINE, LINE, LINE, DONE], vec![Reply::Yes, Reply::Yes]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 3, 1));
    assert_eq!(f.aims.last().unwrap(), &Aim { at: (60, 60), of: vec![], on: vec![42, 7] });
    assert!(f.asked.iter().all(|a| a.1) && !f.asked[3].0.contains("nothing changed") && f.asked[1].0.contains("drag 30,30 to 60,60: the roof"));
    assert!(f.told.borrow().iter().any(|t| t.starts_with("ask: May I look at a picture of this window, so that I can draw")));
    // A file is asked about each time.
    let mut f = paint("cat.png - Paint", &[LINE, LINE, DONE], vec![Reply::Yes; 3]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 2, 2));
    // It gets a name in between.
    let mut f = paint(new, &[LINE, LINE, DONE], vec![Reply::Yes; 3]);
    f.on_act = hook(|f| {
        f.colour += 1;
        f.window.title = "cat.png - Paint".into();
    });
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 2, 2));
    // No: nothing is drawn, and the next one is asked about again.
    let mut f = paint(new, &[LINE, LINE, DONE], vec![Reply::Yes, Reply::No, Reply::No]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 0, 2));
}
#[test]
fn the_yes_for_a_drawing_ends_in_the_middle_of_it() {
    let new = "Untitled - Paint";
    // His hand between two lines: he is waited for, and the next line is asked about again.
    let mut f = paint(new, &[LINE, LINE, DONE], vec![Reply::Yes, Reply::Yes, Reply::GoOn, Reply::Yes]);
    f.on_act = hook(|f| {
        f.colour += 1;
        f.his = [f.acted.len() == 1].into();
    });
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 2, 2));
    // His hand in the middle of a line, where the line itself says so.
    let mut f = paint(new, &[LINE, LINE, DONE], vec![Reply::Yes; 4]);
    f.on_act = None;
    f.dids = [Did::Done, Did::Yours].into();
    assert_eq!((flown(&mut f, &PICTURES), told(&f, EACH)), (done(), 2));
    // A key that brings another picture. The title is the same again, and still there is no yes for all of it any more.
    let open = r#"{"do":[{"key":"ctrl+n"}],"why":"x"}"#;
    let mut f = paint(new, &[LINE, open, LINE, LINE, DONE], vec![Reply::Yes; 5]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH), told(&f, "ask: Draw one line")), (done(), 4, 3, 2));
    // It had a name at the first look.
    let mut f = paint("cat.png - Paint", &[r#"{"do":[{"press":1}],"why":"x"}"#, LINE, LINE, DONE], vec![Reply::Yes; 5]);
    f.on_act = hook(|f| {
        f.colour += 1;
        f.window.title = "Untitled - Paint".into();
    });
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, "ask: Draw one line")), (done(), 3, 2));
    // To save it is asked about.
    let mut f = paint(new, &[LINE, r#"{"do":[{"key":"ctrl+s"}],"why":"x"}"#, DONE], vec![Reply::Yes, Reply::Yes, Reply::No]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, "ask")), (done(), 1, 3));
}
#[test]
fn a_drag_has_the_gates_of_a_point() {
    let new = "Untitled - Paint";
    // Something else lies at an end by what Windows says, or what is seen there has changed.
    let mut f = paint(new, &[LINE, DONE], vec![Reply::Yes; 3]);
    f.else_there = true;
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 0, 0));
    let mut f = paint(new, &[LINE, DONE], vec![Reply::Yes; 3]);
    f.on_think = hook(|f| f.colour = 7);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 0));
    assert!(f.asked[1].0.contains("the picture has changed"));
    // An end beside the canvas, another program, and no picture.
    let mut f = paint(new, &[r#"{"do":[{"drag":[30,30,95,60],"what":"the roof"}],"why":"x"}"#, DONE], vec![Reply::Yes; 3]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), told(&f, EACH)), (done(), 0, 0));
    assert!(f.asked[1].0.contains("both ends of a drag have to be on the canvas"));
    let mut f = paint(new, &[LINE, DONE], vec![Reply::Yes; 3]);
    f.window.exe = r"C:\x\app.exe".into();
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), f.pictures), (done(), 0, 0));
    let mut f = paint(new, &[LINE, DONE], vec![Reply::No]);
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len(), f.pictures), (done(), 0, 0));
    // A stop in the middle is the end, and what was only half drawn is not begun anew.
    let mut f = paint(new, &[LINE, DONE], vec![Reply::Yes; 3]);
    f.dids = [Did::Stopped].into();
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (End::Stopped, 1));
    let mut f = paint(new, &[LINE, DONE], vec![Reply::Yes; 3]);
    f.dids = [Did::Not("only a part was drawn")].into();
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (done(), 1));
    assert!(f.asked[1].0.contains("only a part was drawn"));
}
#[test]
fn a_drag_that_draws_nothing_is_told_and_ends() {
    let mut f = paint("Untitled - Paint", &[LINE; 9], vec![Reply::Yes; 3]);
    f.on_act = None;
    assert_eq!((flown(&mut f, &PICTURES), f.acted.len()), (End::Over(Over::Still), 3));
    assert!(f.asked[1].0.contains("nothing changed"));
}
fn flown_for(f: &mut Fake, said: &str) -> End {
    fly(f, Scope { said: said.into(), goal: said.into(), ..Default::default() }, &NOW, false)
}
fn told(f: &Fake, what: &str) -> usize {
    f.told.borrow().iter().filter(|t| t.starts_with(what)).count()
}
#[test]
fn his_hand_on_the_mouse_pauses_it() {
    // Before the action, also where that would need no mouse.
    let run = |his: &[bool], replies: Vec<Reply>| {
        let mut f = fake(vec![button(1, "Bold")], &[&press(1), DONE], replies);
        f.his = his.iter().copied().collect();
        f.on_wait = hook(|f| assert!(f.acted.is_empty()));
        let end = flown(&mut f, &NOW);
        (end, f.acted.len(), told(&f, "yours"))
    };
    assert_eq!(run(&[true], vec![Reply::GoOn]), (done(), 1, 1));
    assert_eq!(run(&[true], vec![Reply::Yes]), (done(), 1, 1));
    assert_eq!(run(&[true], vec![Reply::No]), (End::Stopped, 0, 1));
    assert_eq!(run(&[true], vec![]), (End::NoAnswer, 0, 1));
    assert_eq!(run(&[false], vec![]), (done(), 1, 0));
    // Between two actions of the same answer.
    let two = r#"{"do":[{"press":1},{"press":2}],"why":"x"}"#;
    let mut f = fake(vec![button(1, "Bold"), button(2, "Copy")], &[two, DONE], vec![Reply::No]);
    f.his = [false, true].into();
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (End::Stopped, 1));
}
#[test]
fn a_yes_does_not_hold_after_his_hand() {
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes, Reply::GoOn, Reply::No]);
    // He moves it after his yes, and not on the way to it: that is forgotten.
    f.on_wait = hook(|f| {
        if f.replies.len() == 3 {
            f.his = [true].into();
        }
    });
    assert_eq!((flown(&mut f, &NOW), f.acted.len(), told(&f, "yours")), (done(), 1, 0));
    assert!(f.forgotten > 0);
    let mut f = fake(vec![button(1, "Delete")], &[&press(1), DONE], vec![Reply::Yes, Reply::GoOn, Reply::No]);
    f.on_look = hook(|f| {
        if f.replies.len() == 2 && f.told.borrow().iter().all(|t| t != "yours") {
            f.his = [true].into();
        }
    });
    f.dids = [Did::Yours].into();
    assert_eq!((flown(&mut f, &NOW), told(&f, "yours"), told(&f, "ask")), (done(), 1, 2));
}
#[test]
fn a_text_that_was_not_taken_is_said_so() {
    let type_it = r#"{"do":[{"type":1,"text":"10"}],"why":"x"}"#;
    let cell = |v: &str| Thing { value: v.into(), ..thing(1, Kind::Cell, "B2") };
    let run = |after: &'static str| {
        let mut f = fake(vec![cell("")], &[type_it, DONE], vec![]);
        f.window.exe = "EXCEL.EXE".into();
        f.on_act = hook(move |f| f.window.things = vec![Thing { value: after.into(), ..thing(1, Kind::Cell, "B2") }, thing(3, Kind::Text, "Ready")]);
        assert_eq!((flown_for(&mut f, "put 10 into excel"), f.acted.len()), (done(), 1));
        f.asked[1].0.contains("the text does not stand there")
    };
    assert!(run("") && !run("10"));
}
#[test]
fn an_editor_gets_a_new_page_before_anybody_is_asked() {
    let text = |id: i32, v: &str| Thing { value: v.into(), lines: true, marked: Some(false), ..thing(id, Kind::Document, "Text editor") };
    let type_it = r#"{"do":[{"type":1,"text":"buy milk"}],"why":"x"}"#;
    let old = |opens: bool| {
        let mut f = fake(vec![text(1, "dear diary"), button(2, "Add New Tab")], &[type_it, DONE], vec![]);
        (f.window.exe, f.window.title) = ("Notepad.exe".into(), "diary - Notepad".into());
        f.on_act = hook(move |f| {
            if opens && f.acted.len() == 1 {
                (f.window.things[0], f.window.title) = (Thing { value: String::new(), id: vec![5], ..f.window.things[0].clone() }, "Untitled - Notepad".into());
            } else if opens {
                f.window.things[0].value = "buy milk".into();
            }
        });
        f
    };
    let mut f = old(true);
    f.on_think = hook(|f| assert!(!f.acted.is_empty(), "the new page comes first"));
    assert_eq!(flown_for(&mut f, "open notepad and write buy milk"), done());
    assert_eq!((f.acted[0].as_str(), f.acted.len(), f.asked.len()), ("Press(2) Add New Tab", 2, 2));
    // No new page comes: it tries so often, and nothing is ever written into the old one.
    let mut f = old(false);
    flown_for(&mut f, "open notepad and write buy milk");
    assert!(!f.acted.is_empty() && f.acted.iter().all(|a| a.contains("Add New Tab")), "{:?}", f.acted);
    // He means the old one.
    let mut f = old(false);
    f.answers = [DONE.to_string()].into();
    assert_eq!((flown_for(&mut f, "read this note to me"), f.acted.len()), (done(), 0));
}
/// The Explorer with one thing marked, and the box in which it gets its name. The question takes the keyboard, and the box goes.
fn boxed(comes_back: impl Fn(&mut Fake) + 'static) -> Fake {
    let real = || Some(smooth_core::pilot::Real::File("txt".into()));
    let the_box = move |id: i32| Thing { focused: true, value: "notes.txt".into(), real: real(), ..thing(id, Kind::Edit, "Name") };
    let item = Thing { on: Some(true), real: real(), ..thing(2, Kind::ListItem, "notes.txt") };
    let mut f = fake(vec![the_box(1), item], &[r#"{"do":[{"type":1,"text":"notes.exe"}],"why":"x"}"#, DONE], vec![Reply::Yes, Reply::No]);
    (f.window.exe, f.window.marked) = (r"C:\Windows\explorer.exe".into(), Some(1));
    f.on_wait = hook(|f| f.window.things.retain(|t| t.kind != Kind::Edit));
    f.on_act = hook(move |f| {
        if f.acted.len() == 1 {
            f.window.things.insert(0, the_box(9));
            comes_back(f);
        }
    });
    f
}
#[test]
fn the_box_for_a_name_is_opened_again_after_his_yes() {
    let mut f = boxed(|_| {});
    assert_eq!(flown(&mut f, &NOW), done());
    assert_eq!((f.acted.len(), told(&f, "ask")), (2, 1), "{:?} {:?}", f.acted, f.told.borrow());
    assert!(f.acted[0].starts_with("Key(F(2))") && f.acted[1].starts_with("Type"));
    // Another thing is marked by then, or the box is on another one, or nothing comes: it is not written.
    let mut f = boxed(|f| f.window.things[0].value = "other.txt".into());
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
    let mut f = boxed(|f| f.window.things.retain(|t| t.kind != Kind::Edit));
    assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 1));
    for change in [0, 1, 2, 3] {
        let mut f = boxed(|_| {});
        f.on_wait = hook(move |f| {
            f.window.things.retain(|t| t.kind != Kind::Edit);
            match change {
                0 => f.window.things[0].id = vec![7],
                1 => f.window.things.push(Thing { on: Some(true), ..thing(3, Kind::ListItem, "b.txt") }),
                2 => f.window.marked = Some(2),
                _ => f.window.marked = None,
            }
        });
        assert_eq!((flown(&mut f, &NOW), f.acted.len()), (done(), 0), "{change}");
    }
}
#[test]
fn he_is_not_asked_the_same_for_ever() {
    let run = |changes: bool| {
        let all: Vec<String> = std::iter::repeat_n(press(1), 4).chain([DONE.to_string()]).collect();
        let mut f = fake(vec![button(1, "Delete")], &all.iter().map(String::as_str).collect::<Vec<_>>(), (0..4).map(|_| Reply::Yes).collect());
        // The menu it stands in goes with the question.
        f.dids = (0..4).map(|_| if changes { Did::Done } else { Did::Not("it is not there any more") }).collect();
        if changes {
            f.on_act = hook(|f| f.window.things.push(thing(10 + f.acted.len() as i32, Kind::Text, "row")));
        }
        let end = flown(&mut f, &NOW);
        (told(&f, "ask"), end == done())
    };
    // Where nothing comes of his yes the third one is not asked for, and as nothing changes any more it ends there.
    assert_eq!((run(false), run(true)), ((2, false), (4, true)));
}
#[test]
fn a_folder_that_was_just_made_is_named_without_a_question() {
    let run = |makes: &str| {
        let name = r#"{"do":[{"type":1,"text":"pilot test"}],"why":"x"}"#;
        let mut f = fake(vec![button(4, "Refresh")], &[makes, name, DONE], vec![Reply::No]);
        (f.window.exe, f.window.marked) = ("explorer.exe".into(), Some(1));
        f.on_act = hook(|f| {
            if f.acted.len() == 1 {
                f.window.things = vec![Thing { focused: true, value: "New folder".into(), ..thing(1, Kind::Edit, "Name") }, Thing { on: Some(true), ..thing(2, Kind::ListItem, "New folder") }];
            }
        });
        assert_eq!(flown_for(&mut f, "make a new folder called pilot test"), done());
        (f.acted.len(), told(&f, "ask"))
    };
    assert_eq!(run(r#"{"do":[{"key":"ctrl+shift+n"}],"why":"x"}"#), (2, 0));
    // The box came from something else.
    assert_eq!(run(r#"{"do":[{"key":"f2"}],"why":"x"}"#), (1, 1));
}
#[test]
fn a_folder_is_made_in_one_step() {
    let run = |answer: &str, said: &str| {
        let mut f = fake(vec![button(4, "New folder")], &[answer, DONE], vec![Reply::No]);
        (f.window.exe, f.window.folder) = ("explorer.exe".into(), r"C:\Users\x\Documents".into());
        assert_eq!(flown_for(&mut f, said), done());
        let then = f.asked[1].0.clone();
        (f.acted.clone(), told(&f, "ask"), then)
    };
    let make = r#"{"do":[{"folder":"pilot test"}],"why":"x"}"#;
    let (acted, asked, then) = run(make, "make a new folder called pilot test");
    assert!(acted == ["Folder(\"pilot test\") "] && asked == 0 && then.contains("done, the folder is there"), "{acted:?} {then}");
    let (acted, asked, _) = run(make, "make a new folder");
    assert_eq!((acted.len(), asked), (0, 1), "a name that is not his");
    // The old way is answered with this one, before anything is pressed.
    for old in [press(1), r#"{"do":[{"key":"ctrl+shift+n"}],"why":"x"}"#.into()] {
        let (acted, asked, then) = run(&old, "make a new folder called pilot test");
        assert!(acted.is_empty() && asked == 0 && then.contains("make a new folder with"), "{then}");
    }
}
#[test]
fn the_field_gets_the_keyboard_back_before_the_key() {
    let enter = r#"{"do":[{"key":"enter"}],"why":"x"}"#;
    let run = |keeps: bool, after: Option<&'static str>| {
        let line = Thing { focused: true, value: "evil.example/x".into(), ..thing(1, Kind::Edit, "Address and search bar") };
        let mut f = fake(vec![line, button(2, "Reload")], &[enter, DONE], vec![Reply::Yes, Reply::Yes]);
        (f.window.exe, f.window.pages, f.keeps) = (r"C:\x\brave.exe".into(), vec!["https://example.com/".into()], keeps);
        // The question takes the keyboard.
        f.on_wait = hook(move |f| {
            f.window.things[0].focused = false;
            if let Some(v) = after {
                f.window.things[0].value = v.into();
            }
        });
        assert_eq!(flown(&mut f, &NOW), done());
        (f.acted.len(), f.given.len(), told(&f, "ask"), f.asked[1].0.clone())
    };
    let (acted, given, asked, _) = run(false, None);
    assert_eq!((acted, given, asked), (1, 1, 1));
    let (acted, _, asked, then) = run(true, None);
    assert!(acted == 0 && asked == 1 && then.contains("did not get it back"), "{then}");
    // Something else stands there by then: that is not what he said yes to.
    let (acted, _, asked, then) = run(false, Some("evil.example/other"));
    assert!(acted == 0 && asked == 1 && then.contains("it changed while he was asked"), "{then}");
}
#[test]
fn a_blind_moment_is_not_the_end() {
    let run = |blind: Blind, times: usize, most: usize| {
        let (mut looks, mut waits) = (0, 0);
        let r = patiently(
            || {
                looks += 1;
                if looks > times { Ok(()) } else { Err(blind.clone()) }
            },
            || {
                waits += 1;
                waits <= most
            },
        );
        (r, looks)
    };
    assert_eq!((run(Blind::Nothing, 2, 15), run(Blind::Gone, 3, 15)), ((Ok(()), 3), (Ok(()), 4)));
    assert_eq!(run(Blind::Gone, 99, 15), (Err(Blind::Gone), 16), "but not for ever");
    // What is shut is shut, and nobody waits until it opens.
    assert_eq!((run(Blind::Shut(Own::Closed), 1, 15), run(Blind::Hangs, 1, 15)), ((Err(Blind::Shut(Own::Closed)), 1), (Err(Blind::Hangs), 1)));
}
#[test]
fn what_comes_late_is_waited_for() {
    let ms = Duration::from_millis;
    // Nothing has happened yet, and then nothing will.
    assert!(!quiet(Some(1), 1, 1, ms(600)) && quiet(Some(1), 1, 1, LATE));
    // It has changed and stands still, or is still changing.
    assert!(quiet(Some(1), 2, 2, ms(600)) && !quiet(Some(1), 1, 2, ms(600)) && !quiet(Some(1), 2, 3, LATE));
    assert!(quiet(None, 1, 1, ms(300)));
}
