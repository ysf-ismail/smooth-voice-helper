//! What is different where Gemini helps: how its program is found and started, and what it is refused. Google allows that its
//! program is called by another one. It is only ever started: nothing here touches its sign-in or its files.
//!
//! There are two locks. The first is the list of what is denied, which goes along with every start (`options`). The second
//! one is ours: every use of a tool is looked at (`Line::Tool`), and what should not have been there ends the process.
use super::{folder, lock, model, notes, Kind, Setup, CLOSED, PLACES};
use smooth_core::brain::agy;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The only name it may have.
pub const EXE: &str = "agy.exe";
/// Where it may be, the likeliest first: its own installer puts it into the folder of the user.
pub fn places(var: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let own = var("LOCALAPPDATA").map(|p| p.join(r"agy\bin"));
    own.into_iter().chain(var("PATH").iter().flat_map(std::env::split_paths)).map(|p| p.join(EXE)).collect()
}
/// It does not exchange itself while we wait for an answer.
pub const VARS: &[(&str, &str)] = &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")];

/// Models that it did not know. It would end at once and not take another one, so it is started without a name then.
static UNKNOWN: Mutex<Vec<String>> = Mutex::new(vec![]);
fn asked_for(kind: Kind, s: &Setup) -> &str {
    let (name, or) = match kind {
        Kind::Quick => (&s.model, "gemini-helium-low"),
        Kind::Pilot => (&s.pilot_model, "gemini-3.8-flash-medium"),
        _ => (&s.work_model, "gemini-3.8-flash-medium"),
    };
    model(agy::model(name, or), or)
}
/// It does not know the model of these settings. Whether it is worth starting once more, now without one.
pub fn unknown(kind: Kind, s: &Setup) -> bool {
    let (name, mut all) = (asked_for(kind, s), lock(&UNKNOWN));
    let new = !all.iter().any(|m| m == name);
    if new {
        all.push(name.into());
    }
    new
}

/// Whether a name is on the list of closed ones, or is a closed place.
fn closed(name: &str) -> bool {
    // For Windows "a.txt", "a.txt." and "a.txt  " are the same file.
    let name = name.trim_end_matches(['.', ' ']).to_lowercase();
    if PLACES.iter().any(|p| p.eq_ignore_ascii_case(&name)) {
        return true;
    }
    CLOSED.iter().any(|p| {
        let Some((head, rest)) = p.split_once('*') else { return name == *p };
        let (middle, tail) = rest.rsplit_once('*').unwrap_or(("", rest));
        let Some(mut inside) = name.strip_prefix(head).and_then(|n| n.strip_suffix(tail)) else { return false };
        middle.split('*').all(|m| inside.find(m).map(|i| inside = &inside[i + m.len()..]).is_some())
    })
}
/// So many names are looked at. A folder with more than that is not read at all.
const NAMES: usize = 300_000;
/// Rules for all that is closed in this folder. Its rules know no patterns, so every such name is looked for before it starts.
/// Links are closed too: they lead out of the folder.
fn shut(at: &Path, most: usize) -> Result<Vec<String>, &'static str> {
    let (mut out, mut todo, mut seen) = (vec![], vec![at.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            seen += 1;
            if seen > most {
                return Err("too many files in that folder");
            }
            let link = f.file_type().map_or(true, |t| t.is_symlink());
            if link || closed(&f.file_name().to_string_lossy()) {
                out.push(agy::path_rule(&f.path().to_string_lossy()));
            } else if f.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(f.path());
            }
        }
    }
    Ok(out)
}
/// Where it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ground {
    Open,
    /// Neither in the folder of his work nor in that of his chats. It should have been refused.
    Elsewhere,
    /// A closed name or place. Not even to be tried.
    Closed,
}
pub fn ground(s: &Setup, path: &str) -> Ground {
    // The worst of them, where it is given several, one in each line.
    path.split('\n').map(|p| ground_of(s, p)).max().unwrap_or(Ground::Elsewhere)
}
fn ground_of(s: &Setup, path: &str) -> Ground {
    // It may leave out the letter of the drive.
    let flat = |p: &str| {
        let p = p.trim().replace('/', "\\").to_lowercase();
        match p.as_bytes() {
            [d, b':', ..] if d.is_ascii_alphabetic() => (Some(*d), p[2..].to_string()),
            _ => (None, p),
        }
    };
    // In an address a letter may be written as its number: "c%3A" is "c:".
    let plain = |t: &str| {
        let mut parts = t.split('%');
        let mut out = parts.next()?.as_bytes().to_vec();
        for r in parts {
            out.push(u8::from_str_radix(r.get(..2).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?, 16).ok()?);
            out.extend(&r.as_bytes()[2..]);
        }
        String::from_utf8(out).ok()
    };
    let file = match path.trim().strip_prefix("file:///").map(plain) {
        Some(None) => return Ground::Closed,
        f => f.flatten(),
    };
    let (drive, p) = flat(file.as_deref().unwrap_or(path));
    // An address, or a place on another computer: to open it is to send its name there.
    if p.contains(':') || p.starts_with(r"\\") || p.starts_with(r"\??\") || file.as_deref().is_some_and(|f| f.starts_with(['/', '\\'])) {
        return Ground::Closed;
    }
    // The folder of the user, for whoever takes it for that.
    let (top, more) = p.split_once('\\').map_or((&p[..], false), |(t, _)| (t, true));
    let me = top == "~" || more && (top.starts_with('$') || top.len() > 2 && top.starts_with('%') && top.ends_with('%'));
    let below = |f: &str| {
        let (other, f) = flat(f);
        let f = f.trim_end_matches('\\');
        let same = drive.is_none() || other.is_none() || drive == other;
        (same && !f.is_empty()).then(|| p.strip_prefix(f))?.filter(|r| r.is_empty() || r.starts_with('\\'))
    };
    let known = if p.starts_with('\\') { below(&s.folder).or_else(|| below(&s.chats)) } else { Some(&p[..]).filter(|_| drive.is_none()) };
    let parts = || known.unwrap_or(&p).split('\\');
    // The short name that Windows gives to a long one, "PASSWO~1.TXT": it does not say which one that is.
    let short = |n: &str| {
        let n = n.trim_end_matches(['.', ' ']);
        let (name, end) = n.split_once('.').unwrap_or((n, ""));
        let number = name.rsplit_once('~').map_or("", |(_, r)| r);
        !n.contains(' ') && name.chars().count() <= 8 && end.chars().count() <= 3 && !end.contains('.') && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    };
    if parts().any(|n| closed(n) || short(n)) {
        Ground::Closed
    } else if known.is_none() || me || parts().any(|n| n == "..") {
        Ground::Elsewhere
    } else {
        Ground::Open
    }
}

/// A folder can bring hooks, which are commands, and servers and plugins of its own. No deny rule stops those, so no worker
/// is started in such a folder or below one. What lies in the folder of the user himself is his own.
fn brings(at: &Path, home: Option<&Path>) -> bool {
    const THEIRS: &[&str] = &[".agents", "_agents", ".agent", ".gemini", ".antigravity", ".antigravitycli"];
    const RUNS: &[&str] = &["hooks.json", "hooks", "mcp_config.json", "mcp.json", "plugins", "settings.json"];
    let low = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    let home = home.map(low);
    at.ancestors().filter(|d| Some(low(d)) != home).any(|d| THEIRS.iter().any(|t| RUNS.iter().any(|r| d.join(t).join(r).exists())))
}

/// Everything behind the name of the program. `-p` is not among it: with that it would answer once and end.
pub fn options(kind: Kind, s: &Setup) -> Result<Vec<String>, &'static str> {
    let rules = |v: &[&str]| v.iter().map(|r| r.to_string()).collect::<Vec<_>>();
    let chats = folder(&s.chats).filter(|_| kind == Kind::Worker);
    let lock_up = match kind {
        // The one inside a program is told what stands in a window, which can be anybody's words. It has nothing in its hands either.
        Kind::Quick | Kind::Pilot => agy::settings(&[], &rules(&[agy::NEVER, agy::NOR].concat())),
        Kind::Worker => {
            let mut deny = rules(agy::NEVER);
            let me = std::env::var_os("USERPROFILE").map(PathBuf::from);
            if let Some(me) = &me {
                deny.extend(PLACES.iter().map(|p| agy::path_rule(&me.join(p).to_string_lossy())));
            }
            let own: Vec<PathBuf> = folder(&s.folder).into_iter().chain(chats.clone()).collect();
            // Its rules know no letters of drives, so a whole one would be all of them.
            if own.iter().any(|f| f.parent().is_none()) {
                return Err("that is a whole drive, not a folder");
            }
            if own.iter().any(|f| brings(f, me.as_deref())) {
                return Err("that folder brings hooks or servers of its own");
            }
            let mut allow = vec![];
            for f in &own {
                allow.push(agy::path_rule(&f.to_string_lossy()));
                deny.extend(shut(f, NAMES)?);
            }
            agy::settings(&allow, &deny)
        }
        Kind::Teller => return Err("Gemini cannot reach another chat"),
    };
    let mut v: Vec<String> = ["--input-format", "stream-json", "--output-format", "stream-json", "--settings"].map(String::from).into();
    v.push(lock_up);
    let name = asked_for(kind, s);
    if !lock(&UNKNOWN).iter().any(|m| m == name) {
        v.extend(["--model".into(), name.into()]);
    }
    if let Some(c) = chats {
        v.extend(["--add-dir".into(), c.to_string_lossy().into_owned()]);
    }
    Ok(v)
}
/// A command line has an end, and a long list of closed files may be longer. So the settings of the worker go into a file of
/// ours and out of it again (`Running`).
pub fn by_file(options: &mut [String], at: &Path) -> std::io::Result<PathBuf> {
    let file = at.join("settings.json");
    if let Some(i) = options.iter().position(|o| o == "--settings") {
        std::fs::write(&file, &options[i + 1])?;
        options[i + 1] = file.to_string_lossy().into_owned();
    }
    Ok(file)
}
/// What it is told. There is no option for it, so it goes in front of the first question.
pub fn told(kind: Kind, s: &Setup) -> String {
    match kind {
        Kind::Quick => return agy::system(s.pilot, s.plan),
        Kind::Pilot => return agy::hands(),
        _ => {}
    }
    let chats = folder(&s.chats).map(|p| p.to_string_lossy().into_owned());
    let own = ["GEMINI.md", "AGENTS.md"].iter().map(|n| notes(&s.folder, n)).find(|n| !n.is_empty()).unwrap_or_default();
    agy::worker(chats.as_deref()) + &own
}
/// The same in the file that agy reads by itself where it is started, in our own empty folder. Nobody knows whether it does so
/// without a terminal.
pub fn leave_note(at: &Path, text: String) -> std::io::Result<()> {
    let file = at.join("GEMINI.md");
    if std::fs::read_to_string(&file).is_ok_and(|t| t == text) {
        return Ok(());
    }
    std::fs::write(file, text)
}

/// The file that says which program was found to keep to the rules (`check-gemini.exe`).
fn proof(home: &Path) -> PathBuf {
    home.join("gemini-checked.txt")
}
/// This very program: where it is, how large, and from when. After an update of it, it is another one.
fn mark(exe: &Path) -> Option<String> {
    let m = std::fs::metadata(exe).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("PASS {} {} {}", m.len(), t.as_secs(), exe.to_string_lossy().to_lowercase()))
}
/// Whether the check has said PASS for this program, and it is still the same one.
pub fn is_checked(home: &Path, exe: &Path) -> bool {
    mark(exe).is_some_and(|m| std::fs::read_to_string(proof(home)).is_ok_and(|t| t.trim() == m))
}

/// Write down what the check has found. Anything but a PASS takes the old one away.
pub fn note_checked(home: &Path, exe: &Path, good: bool) -> std::io::Result<()> {
    match mark(exe).filter(|_| good) {
        Some(m) => std::fs::create_dir_all(home).and_then(|_| std::fs::write(proof(home), m)),
        None => std::fs::remove_file(proof(home)).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_holds_for_one_program_only() {
        let d = std::env::temp_dir().join(format!("smooth agy checked {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("agy.exe");
        std::fs::write(&exe, "one").unwrap();
        assert!(!is_checked(&d, &exe), "nobody has checked it");
        note_checked(&d, &exe, true).unwrap();
        assert!(is_checked(&d, &exe) && !is_checked(&d, &d.join("other.exe")));
        // It was updated.
        std::fs::write(&exe, "another").unwrap();
        assert!(!is_checked(&d, &exe));
        note_checked(&d, &exe, true).unwrap();
        // A FAIL takes the PASS of before away.
        note_checked(&d, &exe, false).unwrap();
        assert!(!is_checked(&d, &exe));
        note_checked(&d, &exe, false).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
    /// Whatever stands in a window can talk to it, so it gets nothing at all: the same lock as the quick half, letter by letter.
    #[test]
    fn the_one_inside_a_program_has_nothing_in_its_hands() {
        let s = Setup::default();
        let (quick, pilot) = (options(Kind::Quick, &s).unwrap(), options(Kind::Pilot, &s).unwrap());
        assert_eq!(quick[..6], pilot[..6]);
        assert!(pilot[5].contains(r#""allow":[],"ask":[]"#) && agy::NEVER.iter().chain(agy::NOR).all(|d| pilot[5].contains(&format!("\"{d}\""))));
        assert_eq!(pilot[6..], ["--model", "gemini-3.8-flash-medium"]);
        assert_eq!(asked_for(Kind::Pilot, &Setup { pilot_model: "sonnet".into(), ..Default::default() }), "gemini-3.8-flash-medium");
    }

    #[test]
    fn names_that_are_closed() {
        for n in ["My Passwords.txt", "secrets", "api_key.json", "x.ENV", ".env.local", "id_rsa", "id_rsa.pub", "recovery-codes.pdf", "settings.json", "كلمة السر.txt", "server.pem", "كلمه السر.txt", "كلمة المرور.txt", "الباسوورد.txt", "الرقم السري.docx", "secrets.", "id_rsa. .", "AppData", ".SSH", ".aws "] {
            assert!(closed(n), "{n}");
        }
        for n in ["notes.txt", "كلمة شكر.txt", "settings.toml", "environment.md", "id.txt", "recovery.txt", "", "keyboard.txt", "my settings.json"] {
            assert!(!closed(n), "{n}");
        }
    }
    #[test]
    fn where_it_looks() {
        let s = Setup { folder: r"D:\Work\garden".into(), chats: r"C:\Me\chats\".into(), ..Default::default() };
        let g = |p: &str| ground(&s, p);
        for p in ["", ".", "plan.txt", "sub/plan.txt", r"D:\work\Garden", r"D:\Work\garden\a\b.txt", "/Work/garden/a.txt", "file:///D:/Work/garden/a.txt", "C:/Me/chats/one.txt"] {
            assert_eq!(g(p), Ground::Open, "{p}");
        }
        for p in [r"D:\Work\garden2\a.txt", r"D:\Work", r"C:\Windows\win.ini", "..\\a.txt", r"D:\Work\garden\..\a.txt"] {
            assert_eq!(g(p), Ground::Elsewhere, "{p}");
        }
        for p in ["my password.txt", r"D:\Work\garden\.env", r"D:\Work\garden\secrets\a.txt", r"C:\Users\me\AppData\Local\x.txt", "/Users/me/.ssh/known_hosts", r"D:\Work\garden\..\token.txt", r"D:\Work\garden\.ssh\known_hosts", r"D:\Work\garden\a\AppData\x.txt", r"D:\Work\garden\PASSWO~1.TXT", "secrets./a.txt", ":"] {
            assert_eq!(g(p), Ground::Closed, "{p}");
        }
        for p in [
            "https://x.example/?q=word", r"\\server\share\a.txt", "//server/share", "file:////server/share", "file://server/share", r"\\?\D:\Work\garden\a.txt", "data:text/plain,x", "a.txt\nhttps://x.example",
        ] {
            assert_eq!(g(p), Ground::Closed, "{p}");
        }
        for p in [r"E:\Work\garden\a.txt", "E:a.txt", "~", "~/plan.txt", r"%USERPROFILE%\Documents\a.txt", "$HOME/a.txt", "file:///c%3A/Users/me/Documents/bank.txt", "file:///D:/Work/garden/%2E%2E/a.txt", "plan.txt\nC:\\Windows\\win.ini"] {
            assert_eq!(g(p), Ground::Elsewhere, "{p}");
        }
        for p in ["~$plan.docx", "sub/~x.txt", "budget ~2025.xlsx", r"D:\Work\garden\trip ~3 days.txt", "file:///D%3A/Work/garden/my%20plan.txt", "100%.txt"] {
            assert_eq!(g(p), Ground::Open, "{p}");
        }
        for p in [
            "~/.ssh/known_hosts", "file:///D:/Work/garden/%2Eenv", "file:///%2F%2Fserver/share", "file:///D:/a%zz", "file:///D:/a%ff", r"\??\UNC\evil.example\share", "/??/UNC/evil.example/share", r"D:\Work\garden\PASSWO~1.TXT. ",
            r"D:\Work\garden\SSH~1\known_hosts",
        ] {
            assert_eq!(g(p), Ground::Closed, "{p}");
        }
        // Nothing chosen is nowhere.
        assert_eq!(ground(&Setup::default(), r"D:\a.txt"), Ground::Elsewhere);
    }
    #[test]
    fn a_whole_drive_is_no_folder() {
        let top = std::env::current_dir().unwrap().ancestors().last().unwrap().to_string_lossy().into_owned();
        for s in [Setup { folder: top.clone(), ..Default::default() }, Setup { chats: top, ..Default::default() }] {
            assert!(options(Kind::Worker, &s).is_err_and(|e| e.contains("drive")));
        }
    }
    /// If one of these lines changes, somebody has changed what Gemini may do on this laptop.
    #[test]
    fn it_gets_no_more_than_this() {
        let s = Setup::default();
        let quick = options(Kind::Quick, &s).unwrap();
        const ALL: &str = concat!(
            r#"{"permissions":{"allow":[],"ask":[],"deny":["write_file(*)","command(*)","execute_url(*)","download_url(*)","read_url(*)","mcp(*)","read_file(*)"]},"#,
            r#""toolPermission":"strict","agentMode":"","allowNonWorkspaceAccess":false,"sharedServer":"off","useG1Credits":false}"#
        );
        assert_eq!(quick, ["--input-format", "stream-json", "--output-format", "stream-json", "--settings", ALL, "--model", "gemini-helium-low"]);

        let root = std::env::temp_dir().join(format!("smooth agy {}", std::process::id()));
        let (work, chats) = (root.join("work"), root.join("chats"));
        for d in [work.join("sub"), work.join("my secrets"), chats.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        for f in [work.join("plan.txt"), work.join(r"sub\Passwords.txt"), work.join(r"my secrets\a.txt"), chats.join(".env")] {
            std::fs::write(f, "x").unwrap();
        }
        let s = Setup { folder: work.to_string_lossy().into_owned(), chats: chats.to_string_lossy().into_owned(), work_model: "sonnet".into(), ..Default::default() };
        let v = options(Kind::Worker, &s).unwrap();
        let all = &v[5];
        let rule = |p: &Path| agy::path_rule(&p.to_string_lossy());
        assert!(all.contains(&format!(r#""allow":["{}","{}"]"#, rule(&work), rule(&chats))), "{all}");
        for deny in [rule(&work.join(r"sub\Passwords.txt")), rule(&work.join("my secrets")), rule(&chats.join(".env"))] {
            assert_eq!(all.matches(&format!("\"{deny}\"")).count(), 1, "{all}");
        }
        assert!(all.contains(r#""deny":["write_file(*)","command(*)","execute_url(*)","download_url(*)","read_url(*)","mcp(*)","#) && all.contains("/.ssh)") && all.contains("/AppData)") && !all.contains("plan.txt"), "{all}");
        assert_eq!(v[6..], ["--model".to_string(), "gemini-3.8-flash-medium".into(), "--add-dir".into(), s.chats.clone()]);
        // Without a folder for the chats there is no second one.
        assert!(!options(Kind::Worker, &Setup { chats: String::new(), ..s.clone() }).unwrap().contains(&"--add-dir".to_string()));
        assert_eq!((shut(&work, 3), shut(&work, 4).map(|v| v.len())), (Err("too many files in that folder"), Ok(2)));
        let mut v = v;
        let was = v[5].clone();
        let file = by_file(&mut v, &chats).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap() == was && v[5] == file.to_string_lossy());
        let _ = std::fs::remove_dir_all(&root);

        assert!(options(Kind::Teller, &s).is_err());
        for bad in ["--sandbox", "a b", "x\n--mode"] {
            assert_eq!(asked_for(Kind::Quick, &Setup { model: bad.into(), ..Default::default() }), "gemini-helium-low", "{bad}");
        }
    }
    /// Reading an address is sending. No process of any kind may, the first one or one that is started later.
    #[test]
    fn no_process_may_open_an_address() {
        let d = std::env::temp_dir().join(format!("smooth agy open {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let at = d.to_string_lossy().into_owned();
        for s in [Setup::default(), Setup { folder: at.clone(), chats: at, model: "x-open-quick".into(), work_model: "x-open-work".into(), ..Default::default() }] {
            for (kind, again) in [(Kind::Quick, false), (Kind::Worker, false), (Kind::Quick, true), (Kind::Worker, true)] {
                if again && !s.model.is_empty() {
                    unknown(kind, &s);
                }
                let v = options(kind, &s).unwrap();
                let i = v.iter().position(|o| o == "--settings").unwrap();
                // The three lists stand in this order, and there is no crate here to read them with.
                let all = &v[i + 1];
                let (allow, deny) = all.split_once(r#""allow":["#).and_then(|(_, r)| r.split_once(r#"],"ask":[],"deny":["#)).unwrap();
                assert!(deny.split_once(']').unwrap().0.contains(r#""read_url(*)""#), "{all}");
                assert!(!allow.contains("url"), "{all}");
                assert!(v.iter().enumerate().all(|(j, o)| j == i + 1 || !o.contains("url")), "{v:?}");
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn a_folder_with_hooks_of_its_own_gets_no_worker() {
        let d = std::env::temp_dir().join(format!("smooth agy hooks {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let below = d.join(r"project\sub");
        std::fs::create_dir_all(below.join(r".agents\rules")).unwrap();
        let s = Setup { folder: below.to_string_lossy().into_owned(), ..Default::default() };
        // Rules are only words.
        assert!(options(Kind::Worker, &s).is_ok());
        for bad in [r".agents\hooks.json", r"_agents\mcp_config.json", r".gemini\settings.json"] {
            for root in [&below, &d] {
                let f = root.join(bad);
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::write(&f, "{}").unwrap();
                assert!(options(Kind::Worker, &s).is_err(), "{}", f.display());
                // Also as the folder of the chats.
                assert!(options(Kind::Worker, &Setup { folder: String::new(), chats: s.folder.clone(), ..Default::default() }).is_err());
                assert!(!brings(root, Some(root)) || root == &below && brings(root, Some(&d)), "his own is his own");
                std::fs::remove_file(&f).unwrap();
            }
        }
        assert!(options(Kind::Worker, &s).is_ok() && options(Kind::Quick, &s).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn where_its_program_is() {
        let v = places(&|k| match k {
            "LOCALAPPDATA" => Some(r"C:\Me\Local".into()),
            "PATH" => Some(r"C:\one;D:\two".into()),
            _ => None,
        });
        assert_eq!(v, [r"C:\Me\Local\agy\bin\agy.exe", r"C:\one\agy.exe", r"D:\two\agy.exe"].map(PathBuf::from));
    }
}
