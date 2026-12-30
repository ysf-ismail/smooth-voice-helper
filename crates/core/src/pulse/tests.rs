use super::*;

fn data() -> Data {
    let line = r#"{"ok":true,"day":"2027-05-12",
      "blocks":[
        {"id":"b1","date":"2027-05-12","start":"08:30","end":"10:30","subject":"bo","name":"Botany","title":"Video 1","done":false},
        {"id":"b2","date":"2027-05-12","start":"16:30","end":"17:45","subject":"bo","name":"Botany","title":"Repeat video 2","done":false},
        {"id":"b3","date":"2027-05-13","start":"13:15","end":"14:00","subject":"hi","name":"World History","title":"Lecture 4 and Tutorial 3, video 1","done":false}],
      "tasks":[{"id":"t1","title":"Water the fern","date":"2027-05-12","time":"","done":false}],
      "exams":[
        {"subject":"bo","name":"Botany","date":"2027-05-21","time":"10:15","parts":["L1","L2","T1"],"over":["L1"]},
        {"subject":"hi","name":"World History","date":"2027-05-29","time":"15:45","parts":["L1","L2","L3","L4","T3"],"over":[]}],
      "prayers":{"times":{"fajr":"05:35","dhuhr":"13:00","asr":"16:20","maghrib":"19:05","isha":"20:18"},"done":["fajr"],"before":["fajr","dhuhr"]}}"#;
    parse(line).unwrap()
}
fn at(h: i64, m: i64) -> i64 {
    Date::new(2027, 5, 12).at(h * 60 + m)
}
fn told(said: &str, now: i64) -> String {
    let d = data();
    answer(&read(said, &d).unwrap_or_else(|| panic!("not read: {said}")), &d, now, said)
}

#[test]
fn a_prayer_is_missed_only_when_the_next_one_has_come() {
    assert_eq!(told("What prayers did I miss today?", at(17, 0)), "You missed Dhuhr. Asr is still open.");
    assert_eq!(told("What prayers did I miss today?", at(16, 19)), "You haven't missed any prayer. Dhuhr is still open.");
    assert_eq!(told("did I pray asr", at(13, 30)), "Not yet. Asr is at 16:20.");
    assert_eq!(told("Hey Claude, did I pray fajr?", at(17, 0)), "Yes, Fajr is ticked.");
    assert_eq!(told("did i pray dhuhr", at(17, 0)), "No, you missed Dhuhr.");
    assert_eq!(told("which prayers are left", at(17, 0)), "Left: Asr, Maghrib and Isha. You missed Dhuhr.");
    // After midnight the night prayer is still yesterday's, and still open.
    // Read then, the plan is still that of the day before, and the prayers are already of the new one.
    let mut d = data();
    (d.day, d.prayers.day) = ("2027-05-11".into(), "2027-05-12".into());
    assert!(d.holds(at(1, 0)));
    assert_eq!(answer(&Ask::Missed, &d, at(1, 0), "x"), "You missed Asr and Maghrib. Isha is still open.");
    assert_eq!(told("what prayers did i miss", at(1, 0)), "I don't have today's plan yet.", "that of the new day begins at six");
    assert_eq!(told("ايه الصلوات اللي فاتتني النهارده", at(17, 0)), "فاتك الضهر. وقت العصر لسه موجود.");
    assert_eq!(told("هو انا صليت العصر", at(13, 30)), "لسه. العصر الساعة 16:20.");
}

#[test]
fn without_their_times_nothing_is_said_of_the_prayers() {
    let mut d = data();
    d.prayers.times.clear();
    let said = |q: &str| answer(&read(q, &d).unwrap_or_else(|| panic!("not read: {q}")), &d, at(17, 0), q);
    for q in ["what prayers did I miss today", "which prayers are left", "did I pray fajr"] {
        assert_eq!(said(q), "Your planner gave me no prayer times.", "{q}");
    }
    assert_eq!(said("هو انا صليت العصر"), "مفيش مواعيد صلاة جاية من البلانر.");
    assert_eq!(said("I prayed asr"), "Your planner gave me no prayer times. Nothing was ticked.");
    // All the rest is as it was, and the helper gets nothing made up either.
    assert!(said("check my pulse").starts_with("Now: ") && said("tick video 1 botany").starts_with("Tick "));
    let f = facts(&d, at(17, 0));
    assert!(f.contains("Botany") && ["prayer", "missed", "Fajr", "Asr"].iter().all(|w| !f.contains(w)), "{f}");
    // One that is missing is as good as none.
    let mut d = data();
    d.prayers.times.remove("asr");
    assert_eq!(answer(&Ask::Missed, &d, at(17, 0), "x"), "Your planner gave me no prayer times.");
}

#[test]
fn the_plan_is_told_without_anybody_elses_help() {
    assert_eq!(told("what's next", at(8, 0)), "Next is Botany, Video 1 at 08:30.");
    assert_eq!(told("what's next", at(9, 30)), "Now: Botany, Video 1, 1 h left.");
    assert_eq!(told("what do I have today", at(8, 0)), "Today: Botany, Video 1 at 08:30; Botany, Repeat video 2 at 16:30. Tasks: Water the fern.");
    assert_eq!(told("what do I have tomorrow?", at(8, 0)), "Tomorrow: World History, Lecture 4 and Tutorial 3, video 1 at 13:15.");
    assert_eq!(told("how many days to history", at(8, 0)), "17 days to World History: 29 May.");
    assert_eq!(told("how many days to histery", at(8, 0)), "17 days to World History: 29 May.");
    assert_eq!(told("how much is left in botany", at(8, 0)), "Botany: 1 lecture and 1 tutorial left.");
    assert_eq!(told("what are my tasks", at(8, 0)), "Your tasks: Water the fern.");
    assert!(told("check my Pulse", at(17, 0)).starts_with("You missed Dhuhr. Asr is still open. Now:"));
    assert!(told("عندي ايه النهارده", at(8, 0)).starts_with("النهارده: "));
    // Yesterday's answer is not today's.
    let d = data();
    assert_eq!(answer(&Ask::Missed, &d, at(17, 0) + 86_400, "x"), "I don't have today's plan yet.");
}

#[test]
fn what_only_mentions_such_things_goes_on() {
    let d = data();
    for said in ["open the prayer times website", "how many days to christmas", "what did i miss", "play asr", "mark my words", "did i pray too much for this", "why did i miss my prayers so often lately tell me what to do about it please now", "tick the box", "pause the music"] {
        assert_eq!(read(said, &d), None, "{said}");
    }
    assert!(about("should I study history tonight", &d) && about("am I behind for my exams", &d));
    assert!(!about("what is the capital of France", &d) && !about("play some music", &d));
    let f = facts(&d, at(17, 0));
    assert!(f.contains("You missed Dhuhr.") && f.contains("17 days to World History") && f.chars().count() <= 1800, "{f}");
}

fn ticked(said: &str, now: i64) -> Result<Vec<String>, String> {
    let d = data();
    match read(said, &d) {
        Some(Ask::Tick { on, words }) => resolve(on, &words, &d, now, false).map(|c| c.0.iter().map(|v| v.to_string()).collect()),
        other => panic!("{said}: {other:?}"),
    }
}

#[test]
fn only_one_clear_thing_is_ticked() {
    assert_eq!(ticked("tick video 1 and video 2 botany", at(17, 30)).unwrap(), vec![r#"{"kind":"block","id":"b1","on":true}"#, r#"{"kind":"block","id":"b2","on":true}"#]);
    assert_eq!(ticked("tick lecture 4 history", at(17, 30)).unwrap(), vec![r#"{"kind":"lecture","subject":"hi","part":"L4","on":true}"#]);
    assert_eq!(ticked("untick asr", at(17, 30)).unwrap(), vec![r#"{"kind":"prayer","id":"asr","date":"2027-05-12","on":false}"#]);
    assert_eq!(ticked("I prayed asr", at(17, 30)).unwrap().len(), 1);
    assert_eq!(ticked("علم على العصر", at(17, 30)).unwrap().len(), 1);
    assert_eq!(ticked("tick isha", at(1, 0)).unwrap(), vec![r#"{"kind":"prayer","id":"isha","date":"2027-05-11","on":true}"#]);
    assert_eq!(ticked("tick water the fern", at(17, 30)).unwrap(), vec![r#"{"kind":"task","id":"t1","date":"2027-05-12","on":true}"#]);
    // "video 1" is in two subjects; a later prayer; one of two that is not there: nothing at all.
    assert_eq!(ticked("tick video 1", at(17, 30)).unwrap_err(), "Which one: Botany or World History? Nothing was ticked.");
    assert!(ticked("tick maghrib", at(17, 30)).unwrap_err().contains("isn't due yet"));
    assert!(ticked("tick video 1 and video 9 botany", at(17, 30)).unwrap_err().contains("nothing was ticked"));
    assert!(ticked("tick botany", at(17, 30)).unwrap_err().starts_with("Which one:"));
}

#[test]
fn a_lecture_with_no_subject_is_asked_about_where_several_have_it() {
    // Only one of the two has a block named after it.
    let mut d = data();
    d.blocks[1].title = "Watch the Lecture 2 video".into();
    let got = |said: &str, ar: bool| match read(said, &d) {
        Some(Ask::Tick { on, words }) => resolve(on, &words, &d, at(17, 30), ar).map(|c| c.0.iter().map(|v| v.to_string()).collect::<Vec<_>>()),
        other => panic!("{said}: {other:?}"),
    };
    assert_eq!(got("tick lecture 2", false).unwrap_err(), "Which one: Botany or World History? Nothing was ticked.");
    assert!(got("علم على المحاضرة اتنين", true).unwrap_err().starts_with("أنهي واحدة"));
    // Done in one of them already, so only one is left that it can be; and the other way round.
    assert_eq!(got("tick lecture 1", false).unwrap(), vec![r#"{"kind":"lecture","subject":"hi","part":"L1","on":true}"#]);
    assert_eq!(got("untick lecture 1", false).unwrap(), vec![r#"{"kind":"lecture","subject":"bo","part":"L1","on":false}"#]);
    assert!(got("tick lecture 9", false).unwrap_err().contains("nothing was ticked"));
}

#[test]
fn a_word_that_is_only_part_of_a_subject_takes_no_facts_along() {
    let d = data();
    for said in ["why is my network slow", "the world is so loud today", "open network settings", "play the history song", "عايز اعمل عشا", "عايز اتعشى عشاء خفيف"] {
        assert!(!about(said, &d), "{said}");
    }
    for said in ["am I ready for world history", "is botany hard", "صليت العشا ولا لسه", "فاتتني صلاة العشا", "when is isha", "فاتني العصر"] {
        assert!(about(said, &d), "{said}");
    }
}

#[test]
fn the_pill_gets_the_blocks_of_today() {
    let v = day_blocks(&data(), Date::new(2027, 5, 12));
    assert_eq!(v.iter().map(|b| (b.start, b.end, b.done)).collect::<Vec<_>>(), [(510, 630, false), (990, 1065, false)]);
    assert_eq!(parse(r#"{"ok":false,"why":"off"}"#), Err("off".into()));
    assert_eq!(parse("rubbish"), Err("bad".into()));
}

#[test]
fn an_exam_question_gets_the_exams_even_in_a_full_week() {
    let mut d = data();
    let block = d.blocks[0].clone();
    d.blocks.extend((0..60).map(|_| block.clone()));
    let f = facts(&d, at(17, 0));
    assert!(!d.exams.is_empty());
    for e in &d.exams {
        assert!(f.contains(&left(e, false)), "{}", e.name);
    }
}

#[test]
fn nothing_written_down_is_not_finished_and_no_time_is_no_broken_sentence() {
    let d = data();
    let mut e = d.exams[0].clone();
    (e.parts, e.over, e.time) = (vec![], vec![], String::new());
    assert!(!left(&e, false).contains("done") && !left(&e, true).contains("خلص"));
    let day = Date::parse(&e.date).unwrap();
    assert!(until(&e, day, false).ends_with("today.") && until(&e, day, true).ends_with("النهارده."));
}

#[test]
fn a_course_that_ends_in_the_summer_is_not_one_of_the_exams_now() {
    let mut d = data();
    let mut far = d.exams[0].clone();
    (far.subject, far.name, far.date, far.parts, far.over) = ("po".into(), "Pottery course".into(), "2027-11-20".into(), vec![], vec![]);
    d.exams.push(far);
    let said = |q: &str| answer(&read(q, &d).unwrap_or_else(|| panic!("not read: {q}")), &d, at(17, 0), q);
    for q in ["When are my exams?", "امتحاناتي امتى؟", "how much is left to study"] {
        let a = said(q);
        assert!(a.contains("Botany") && a.contains("World History") && !a.contains("Pottery"), "{q}: {a}");
    }
    // Asked for by its name it is there, and for Claude it comes last.
    assert!(said("how many days to pottery").contains("Pottery course"));
    let f = facts(&d, at(17, 0));
    assert!(f.find("Pottery course").unwrap() > f.find("World History").unwrap());
}
