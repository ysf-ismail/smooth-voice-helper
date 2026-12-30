use super::*;

fn data() -> Data {
    parse(
        r#"{"ok":true,"rev":7,"day":"2027-05-12",
      "blocks":[
        {"id":"b1","date":"2027-05-12","start":"08:30","end":"10:30","subject":"bo","name":"Botany","title":"Video 1","done":true},
        {"id":"b2","date":"2027-05-13","start":"22:30","end":"23:30","subject":"hi","name":"World History","title":"Lecture 5","done":false},
        {"id":"x1","date":"2027-05-21","start":"10:15","end":"12:15","subject":"bo","name":"Botany","title":"Exam","exam":true}],
      "tasks":[
        {"id":"t1","title":"Choir","date":"2027-05-12","time":"17:15","repeats":true},
        {"id":"t1","title":"Choir","date":"2027-05-16","time":"17:15","repeats":true},
        {"id":"t2","title":"Water the fern","date":"2027-05-13","time":""}],
      "subjects":[{"id":"bo","name":"Botany"},{"id":"hi","name":"World History"},{"id":"mu","name":"World Music"}]}"#,
    )
    .unwrap()
}
fn at(h: i64, m: i64) -> i64 {
    Date::new(2027, 5, 12).at(h * 60 + m)
}
fn read_all(list: &str) -> Result<Vec<Wish>, String> {
    let a = crate::reply::read(&format!(r#"{{"plan":{list}}}"#), at(12, 0)).map_err(String::from)?;
    if a.missed.is_empty() { Ok(a.plan) } else { Err(a.missed.join(", ")) }
}
fn made(list: &str) -> Result<Edits, String> {
    edits(&read_all(list).unwrap_or_else(|e| panic!("{list}: {e}")), &data(), at(12, 0), false)
}

#[test]
fn a_change_says_what_it_does_and_goes_out_as_pulse_takes_it() {
    for (list, changes, will, asks) in [
        (r#"[{"do":"add_task","title":"Buy milk","date":"2027-05-13","time":"18:00"}]"#, r#"[{"date":"2027-05-13","kind":"task_add","time":"18:00","title":"Buy milk"}]"#, "Add Buy milk tomorrow at 18:00", false),
        (r#"[{"do":"add_task","title":"Buy milk","date":"2027-05-12"}]"#, r#"[{"date":"2027-05-12","kind":"task_add","time":"","title":"Buy milk"}]"#, "Add Buy milk today", false),
        (r#"[{"do":"add_task","title":"Buy milk","date":"2027-05-12","time":""}]"#, r#"[{"date":"2027-05-12","kind":"task_add","time":"","title":"Buy milk"}]"#, "Add Buy milk today", false),
        (
            r#"[{"do":"add_block","subject":"history","title":"Lecture 6","date":"2027-05-15","start":"17:00","end":"18:30"}]"#,
            r#"[{"date":"2027-05-15","end":"18:30","kind":"block_add","start":"17:00","subject":"hi","title":"Lecture 6"}]"#,
            "Add World History, Lecture 6 on Saturday, 17:00 to 18:30",
            false,
        ),
        // Only a new start: it stays an hour long. And a day alone keeps its time.
        (r#"[{"do":"change","id":"b2","start":"16:00"}]"#, r#"[{"end":"17:00","id":"b2","kind":"block_edit","start":"16:00"}]"#, "Move World History, Lecture 5: tomorrow, 16:00 to 17:00", false),
        (r#"[{"do":"change","id":"b2","date":"2027-05-29"}]"#, r#"[{"date":"2027-05-29","id":"b2","kind":"block_edit"}]"#, "Move World History, Lecture 5: on 29 May, 22:30 to 23:30", false),
        (r#"[{"do":"change","id":"t2","time":"10:15"}]"#, r#"[{"id":"t2","kind":"task_edit","time":"10:15"}]"#, "Move Water the fern: tomorrow at 10:15", false),
        (r#"[{"do":"change","id":"t2","title":"Water the cactus"}]"#, r#"[{"id":"t2","kind":"task_edit","title":"Water the cactus"}]"#, "Rename Water the fern to Water the cactus", false),
        // One that repeats is changed for every day it comes, so he is asked, and so he is before anything is lost.
        (r#"[{"do":"change","id":"t1","time":"19:00"}]"#, r#"[{"id":"t1","kind":"task_edit","time":"19:00"}]"#, "Move Choir: today at 19:00, every time it comes", true),
        (r#"[{"do":"delete","id":"b1"}]"#, r#"[{"id":"b1","kind":"block_delete"}]"#, "Delete Botany, Video 1 today, 08:30 to 10:30", true),
        (r#"[{"do":"delete","id":"t1"}]"#, r#"[{"id":"t1","kind":"task_delete"}]"#, "Delete Choir today at 17:15, every time it comes", true),
        (r#"[{"do":"tick","id":"t1","on":true}]"#, r#"[{"date":"2027-05-12","id":"t1","kind":"task","on":true}]"#, "Tick Choir", false),
        (r#"[{"do":"tick","id":"b1","on":false}]"#, r#"[{"id":"b1","kind":"block","on":false}]"#, "Untick Botany, Video 1", false),
        (r#"[{"do":"undo"}]"#, r#"[{"kind":"undo"}]"#, "Undo the last change in your planner", false),
    ] {
        let e = made(list).unwrap_or_else(|e| panic!("{list}: {e}"));
        let same: Value = serde_json::from_str(changes).unwrap();
        assert_eq!((serde_json::from_str::<Value>(&e.changes).unwrap(), e.will.as_str(), e.asks), (same, will, asks), "{list}");
        assert!(!e.did.is_empty() && e.did != e.will);
    }
    let two = made(r#"[{"do":"tick","id":"t1","on":true},{"do":"change","id":"b2","start":"16:00"}]"#).unwrap();
    assert_eq!((two.did.as_str(), two.asks), ("Ticked Choir; Moved World History, Lecture 5: tomorrow, 16:00 to 17:00", false));
    let four = made(&format!("[{}]", ["t1", "t2", "b1", "b2"].map(|id| format!(r#"{{"do":"tick","id":"{id}","on":true}}"#)).join(","))).unwrap();
    assert!(four.asks, "a lot at once waits for a yes");
    let ar = edits(&read_all(r#"[{"do":"add_task","title":"الكورال","date":"2027-05-13","time":"18:00"}]"#).unwrap(), &data(), at(12, 0), true).unwrap();
    assert_eq!((ar.will.as_str(), ar.did.as_str()), ("هضيف الكورال بكرة الساعة 18:00", "ضفت الكورال بكرة الساعة 18:00"));
}

#[test]
fn what_does_not_fit_his_plan_changes_nothing() {
    for (list, why) in [
        (r#"[{"do":"delete","id":"zz"}]"#, "couldn't find that"),
        (r#"[{"do":"change","id":"x1","date":"2027-05-22"}]"#, "Exams are only changed in Pulse"),
        (r#"[{"do":"delete","id":"x1"}]"#, "Exams are only changed in Pulse"),
        (r#"[{"do":"add_task","title":"Choir","date":"2027-05-11"}]"#, "over or too far"),
        (r#"[{"do":"add_task","title":"Choir","date":"2030-05-11"}]"#, "over or too far"),
        (r#"[{"do":"change","id":"t2","date":"2027-04-14"}]"#, "over or too far"),
        // "World" is in two of them, and nothing is guessed.
        (r#"[{"do":"add_block","subject":"World","title":"L","date":"2027-05-13","start":"17:00","end":"18:00"}]"#, "which subject"),
        (r#"[{"do":"add_block","subject":"Cooking","title":"L","date":"2027-05-13","start":"17:00","end":"18:00"}]"#, "which subject"),
        (r#"[{"do":"add_block","subject":"Botany","title":"L","date":"2027-05-13","start":"17:00","end":"16:00"}]"#, "end before it starts"),
        (r#"[{"do":"change","id":"b2","end":"21:00"}]"#, "end before it starts"),
        (r#"[{"do":"change","id":"b2","start":"23:30"}]"#, "past midnight"),
        (r#"[{"do":"change","id":"t2","end":"21:00"}]"#, "has no end"),
        (r#"[{"do":"change","id":"b2","start":"22:30"}]"#, "like that already"),
        (r#"[{"do":"undo"},{"do":"tick","id":"t1","on":true}]"#, "on its own"),
        // The first would be fine. All of it or nothing.
        (r#"[{"do":"tick","id":"t1","on":true},{"do":"delete","id":"zz"}]"#, "couldn't find that"),
    ] {
        let e = made(list).expect_err(list);
        assert!(e.contains(why) && e.ends_with("nothing was changed."), "{list}: {e}");
    }
    // Yesterday's plan is not changed by today's words. An undo needs no plan at all.
    let late = at(12, 0) + 86_400;
    assert!(edits(&read_all(r#"[{"do":"tick","id":"t1","on":true}]"#).unwrap(), &data(), late, false).is_err());
    assert!(edits(&[Wish::Undo], &Data::default(), late, false).is_ok());
}

#[test]
fn a_wrong_shape_is_no_change_at_all() {
    for bad in [
        r#"[{"do":"add_task","title":"Choir","date":"2027-02-30"}]"#,
        r#"[{"do":"add_task","title":"Choir","date":"tomorrow"}]"#,
        r#"[{"do":"add_task","title":"Choir","date":"2027-05-13","time":"24:00"}]"#,
        r#"[{"do":"add_task","title":"Choir","date":"2027-05-13","time":"6pm"}]"#,
        r#"[{"do":"add_task","title":" ","date":"2027-05-13"}]"#,
        r#"[{"do":"add_task","title":"Choir"}]"#,
        r#"[{"do":"add_task","title":"Choir","date":"2027-05-13","repeat":[1]}]"#,
        r#"[{"do":"add_block","subject":"bo","title":"x","date":"2027-05-13","start":"17:00"}]"#,
        r#"[{"do":"change","id":"b1"}]"#,
        r#"[{"do":"change","id":"b1","start":"10:00","time":"11:00"}]"#,
        r#"[{"do":"delete","id":"../b1"}]"#,
        r#"[{"do":"delete","id":""}]"#,
        r#"[{"do":"tick","id":"b1","on":"yes"}]"#,
        r#"[{"do":"undo","id":"b1"}]"#,
        r#"[{"do":"exam_move","id":"b1"}]"#,
        r#"["undo"]"#,
        r#"{"do":"undo"}"#,
        r#"[{"do":"tick","id":"t1","on":true},{"do":"tick","id":"t1"}]"#,
    ] {
        let e = read_all(bad).expect_err(bad);
        assert!(e.starts_with("plan: "), "{bad}: {e}");
    }
    let eleven = format!("[{}]", vec![r#"{"do":"tick","id":"t1","on":true}"#; 11].join(","));
    assert!(read_all(&eleven).unwrap_err().contains("too many"));
}

#[test]
fn what_is_at_the_same_time_is_said() {
    assert_eq!(clash(&[], false), "");
    assert_eq!(clash(&["\"Choir\" overlaps \"Lecture 5\" on 2027-05-13, 17:00 to 18:00", "x"], false), " Careful: Choir overlaps Lecture 5 on 2027-05-13, 17:00 to 18:00.");
    assert!(clash(&["x"], true).contains("في نفس الوقت"));
}

#[test]
fn undo_is_heard_without_anybody_elses_help() {
    for s in ["undo", "undo that", "Undo the last change", "take it back", "take that back please", "رجع اخر تغيير", "رجعها تاني"] {
        assert!(undoes(s, true) && !undoes(s, false), "{s}");
    }
    for s in ["undo the last change in my planner", "undo my planner", "رجع اخر تغيير في البلانر"] {
        assert!(undoes(s, false), "{s}");
    }
    for s in ["back", "undo the send", "take the laptop back to the shop", "what did you undo", "", "put the music back"] {
        assert!(!undoes(s, true), "{s}");
    }
}

#[test]
fn everything_that_may_be_changed_goes_along_with_its_id_and_nothing_else() {
    let t = items(&data(), at(12, 0));
    let want = "today: Wednesday 2027-05-12\nsubjects: Botany, World History, World Music\nb1 | block | Wednesday 2027-05-12 08:30-10:30 | Botany, Video 1 | done\nt1 | task | Wednesday 2027-05-12 17:15 | Choir | repeats\nt2 | task | Thursday 2027-05-13 any time | Water the fern\nb2 | block | Thursday 2027-05-13 22:30-23:30 | World History, Lecture 5";
    assert_eq!(t, want);
    assert_eq!(items(&data(), at(12, 0) + 86_400), "");
    let mut d = data();
    d.tasks.clear();
    d.blocks = (0..300).map(|i| Block { id: format!("i{i}"), date: "2027-05-13".into(), start: "09:00".into(), end: "10:00".into(), title: "x\n| y ".repeat(40), ..Block::default() }).collect();
    let t = items(&d, at(12, 0));
    assert!(t.chars().count() <= 4500 && t.lines().skip(2).all(|l| l.matches('|').count() == 3), "{}", t.len());
}

#[test]
fn the_day_lasts_until_six_in_the_morning() {
    let two = at(26, 0);
    assert_eq!((today(two).key().as_str(), minute(two), minute(at(6, 0)), minute(at(5, 59))), ("2027-05-12", 26 * 60, 360, 1440 + 359));
    let mut d = data();
    assert!(d.holds(two) && d.holds(at(23, 0)) && !d.holds(at(30, 0)));
    d.prayers.day = "2027-05-12".into();
    assert!(!d.holds(two), "the prayers are of the day before, so it is read again");
    // Until it is, what he ticked before midnight still counts, and nothing of it counts for the new day.
    d.prayers.times = [("fajr", "05:35"), ("dhuhr", "13:00"), ("asr", "16:20"), ("maghrib", "19:05"), ("isha", "20:18")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    d.prayers.done = PRAYERS.map(String::from).to_vec();
    assert_eq!(answer(&Ask::Missed, &d, two, "x"), "You haven't missed any prayer.");
    assert_eq!(answer(&Ask::Missed, &d, at(29, 45), "x"), "You haven't missed any prayer. Fajr is still open.");
    assert_eq!((rev(r#"{"today":"x","rev":42,"plan":{}}"#), rev("{}"), rev("no")), (Some(42), None, None));
    assert_eq!((data().rev, parse(r#"{"ok":true}"#).unwrap().rev), (7, -1));
}

#[test]
fn what_the_row_says_is_what_happens() {
    let (d, now) = (data(), at(12, 0));
    let change = |id: &str, date: Option<&str>, start: Option<&str>| Wish::Change { id: id.into(), title: None, date: date.map(String::from), start: start.map(String::from), end: None };
    // The date of a task that repeats is where it begins, and not the day it comes on.
    assert!(edits(&[change("t1", Some("2027-05-15"), None)], &d, now, false).unwrap_err().contains("only changed in Pulse itself"));
    assert!(edits(&[change("t1", None, Some("19:00"))], &d, now, false).unwrap().asks);
    // Each change is worked out from the plan as it is, so two of one thing would be told wrongly.
    assert!(edits(&[change("b2", Some("2027-05-15"), None), change("b2", None, Some("16:00"))], &d, now, false).is_err());
    // A tick on another day names it.
    let e = edits(&[Wish::Tick("b2".into(), true)], &d, now, false).unwrap();
    assert!(e.will.contains("tomorrow"), "{}", e.will);
    assert!(!edits(&[Wish::Tick("t1".into(), true)], &d, now, false).unwrap().will.contains("today"));
}
