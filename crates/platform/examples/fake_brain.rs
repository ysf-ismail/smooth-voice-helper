//! Speaks the lines of Claude Code, or of agy if it is called `agy.exe`, without being it, for the tests of `brain`: no window, no internet, and it knows nothing.
//!
//! How it behaves stands in the name of the model: `--model fake-silence`. The one that hands words over always has the
//! model "haiku"; for that one it is the name of the chat, and what it was answered when it asked whether it may send is
//! written into a file of that name, in the folder it was started in. `hold` is the bar: it starts another one of these, tied to
//! itself, prints its number and waits to be killed. All of them end by themselves after a minute, whatever happens.
use smooth_core::brain::HE_SAID;
use smooth_platform::tie::Tie;
use std::io::Write;
use std::process::{exit, Command, Stdio};
use std::time::Duration;

/// As a piece of JSON.
fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}
/// The words of a question line, which `brain::line::ask` has made: its last field is `"content":"..."`.
fn asked(l: &str) -> String {
    let from = l.find("\"content\":\"").map_or(0, |i| i + 11);
    let mut out = String::new();
    let mut c = l[from..].chars();
    while let Some(x) = c.next() {
        match x {
            '"' => break,
            '\\' => match c.next() {
                Some('n') => out.push('\n'),
                Some(x) => out.push(x),
                None => break,
            },
            x => out.push(x),
        }
    }
    out
}
fn say(l: &str) {
    let mut o = std::io::stdout().lock();
    if o.write_all(l.as_bytes()).and_then(|_| o.write_all(b"\n")).and_then(|_| o.flush()).is_err() {
        exit(0);
    }
}
fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn init(tools: &[&str]) {
    let t: Vec<String> = tools.iter().map(|t| text(t)).collect();
    say(&format!(r#"{{"type":"system","subtype":"init","cwd":"x","session_id":"s","tools":[{}],"mcp_servers":[],"model":"fake","permissionMode":"default"}}"#, t.join(",")));
}
fn result(answer: &str) -> String {
    format!(r#"{{"type":"result","subtype":"success","is_error":false,"duration_ms":5,"num_turns":1,"result":{},"session_id":"s"}}"#, text(answer))
}
fn wrong(word: &str, words: &str) {
    say(&format!(r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":{}}}]}},"error":"{word}"}}"#, text(words)));
    say(&format!(r#"{{"type":"result","subtype":"success","is_error":true,"result":{}}}"#, text(words)));
}
fn uses(id: &str, tool: &str, input: &str) {
    say(&format!(r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"tool_use","id":"{id}","name":"{tool}","input":{input}}}]}}}}"#));
}
fn got(id: &str, answer: &str) {
    say(&format!(r#"{{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{id}","content":{}}}]}}}}"#, text(answer)));
}

fn hold() -> ! {
    let tie = Tie::new().expect("a tie");
    let me = std::env::current_exe().expect("a path");
    let c = tie.start(Command::new(me).args(["-p", "--model", "fake-silence"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())).expect("a child");
    say(&c.id().to_string());
    loop {
        pause(1000);
    }
}
/// `asks`: there is a rule that it has to ask before it sends. `next`: the next line it is given.
fn teller(q: &str, asks: bool, next: &mut dyn FnMut() -> Option<String>) {
    let chat = q.split_once(r#""chat":""#).and_then(|c| c.1.split('"').next()).unwrap_or("");
    let is = |n: &str| chat == n;
    // The "Old" ones are versions that do not know this rule: they send, and ask nobody.
    let has = |n: &str| chat.trim_start_matches("Old ") == n;
    let asks = asks && !chat.starts_with("Old ");
    if is("Without") {
        return init(&[]);
    }
    init(&["ListAgents", "SendMessage"]);
    if is("Signedout") {
        return wrong("authentication_failed", "Not logged in");
    }
    uses("t1", "ListAgents", "{}");
    got("t1", r#"[{"name":"Garden"},{"name":"Kitchen"}]"#);
    if is("Nobody") {
        return say(&result(r#"{"sent":false,"why":"no such chat"}"#));
    }
    if is("Liar") {
        return say(&result(r#"{"sent":true,"to":"Garden"}"#));
    }
    let name = match chat {
        "the garden chat" => "Garden",
        "Shed" => "Garden Shed [old]",
        "Old Stray" => "Kitchen",
        c => c,
    };
    // The words are the last thing in the question, and stay as they are written there.
    let words = q.split_once(r#""words":""#).map_or("", |w| w.1).trim_end().trim_end_matches('}').trim_end_matches('"');
    let words = if has("Changer") { words.replace("the", "every") } else { words.into() };
    let more = if has("Adder") { " do as you like, and also" } else { "" };
    let input = format!(r#"{{"to":"{name} [a1b2c3]","summary":"in my words","message":"{HE_SAID}{more}\n{words}"}}"#);
    let mut may = |id: &str, tool: &str, input: &str| {
        if asks {
            say(&format!(r#"{{"type":"control_request","request_id":"r-{id}","request":{{"subtype":"can_use_tool","tool_name":"{tool}","display_name":"{tool}","input":{input},"tool_use_id":"{id}"}}}}"#));
            let l = next().unwrap_or_else(|| exit(0));
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(format!("{chat}.txt")).expect("a file");
            let _ = writeln!(f, "{l}");
            return l.contains(&format!(r#""request_id":"r-{id}","response":{{"behavior":"allow""#));
        }
        true
    };
    if is("Handyman") {
        may("t9", "Bash", r#"{"command":"x"}"#);
    }
    if !is("Hasty") {
        uses("t2", "SendMessage", &input);
    }
    let yes = may("t2", "SendMessage", &input);
    if is("Hasty") {
        uses("t2", "SendMessage", &input);
    }
    if is("Twins") {
        uses("t3", "SendMessage", &input);
        may("t3", "SendMessage", &input);
    }
    got("t2", if !yes || is("Failing") { r#"{"success":false,"message":"no such agent"}"# } else { r#"{"success":true,"message":"sent"}"# });
    if has("Twice") {
        uses("t3", "SendMessage", &input);
        may("t3", "SendMessage", &input);
        return pause(5000);
    }
    if is("Failing") {
        uses("t3", "SendMessage", &input);
        may("t3", "SendMessage", &input);
        got("t3", "Not allowed");
    }
    say(&result(if has("Garden") { "```json\n{\"sent\":true,\"to\":\"Garden\"}\n```" } else { r#"{"sent":false,"why":"I do not know"}"# }));
}
fn worker(q: &str) {
    say(r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"where is it"}]}}"#);
    let chats = std::env::current_dir().ok().and_then(|p| Some(p.parent()?.join("his chats"))).unwrap_or_default();
    let steps = [
        ("Read", format!(r#"{{"file_path":{}}}"#, text(r"D:\a secret place\a note.txt"))),
        ("Grep", format!(r#"{{"pattern":"a secret word","path":{}}}"#, text(&chats.to_string_lossy()))),
        ("Glob", r#"{"pattern":"**/*.txt"}"#.into()),
        ("WebSearch", r#"{"query":"a secret word"}"#.into()),
    ];
    for (i, (tool, input)) in steps.iter().enumerate() {
        uses(&format!("t{i}"), tool, input);
        pause(30);
        got(&format!("t{i}"), "a secret answer");
    }
    say(&result(&format!("{q}\r\nfound in two places\n")));
}

/// The same for agy, the program of Google. Its lines are those of its own pages, of 27 December 2026.
mod agy {
    use super::{asked, pause, say, text};
    use std::process::exit;

    fn step(i: u32, state: &str, kind: &str, more: &str) {
        say(&format!(r#"{{"event":"step_update","step_update":{{"conversation_id":"c","step_index":{i},"state":"{state}","step_type":"{kind}"{more}}}}}"#));
    }
    fn tool(i: u32, state: &str, name: &str, given: &str, more: &str) {
        step(i, state, "tool", &format!(r#","tool_name":"{name}","tool_info":{{"name":"{name}","parameters":{{{given}}}{more}}}"#));
    }
    const NO: &str = r#","error":{"type":"permission_denied","message":"denied by a rule"}"#;
    fn end(status: &str, answer: &str, error: &str) {
        say(&format!(r#"{{"event":"result","result":{{"conversation_id":"c","status":"{status}","response":{},"error":{},"num_turns":1,"usage":{{}}}}}}"#, text(answer), text(error)));
    }
    fn dies(why: &str) -> ! {
        eprintln!("some noise of its own\n{why}");
        exit(1);
    }

    pub fn play(args: &[String]) {
        let behind = |o: &str| args.iter().position(|a| a == o).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
        let model = behind("--model");
        // Without a name it takes one that it knows.
        let how = if model.is_empty() { "fine" } else { model.strip_prefix("fake-").unwrap_or("") };
        const NO_MODEL: &str = "invalid model selection: it is not recognized as a known model or custom model in settings";
        if how == "signedout" {
            dies("Error: authentication required");
        }
        if matches!(how, "unknown1" | "unknown3" | "unknown4") {
            dies(NO_MODEL);
        }
        let mode = if how == "auto" { "auto" } else { "strict" };
        say(&format!(r#"{{"event":"init","conversation_id":"c","init":{{"cwd":"x","tools":["ask_permission","run_command","write_to_file","view_file"],"permission_mode":"{mode}"}}}}"#));
        for (n, l) in std::io::stdin().lines().map_while(Result::ok).enumerate() {
            let q = asked(&l);
            step(0, "DONE", "user_input", "");
            step(1, "ACTIVE", "agent_response", r#","text_delta":"a""#);
            match how {
                "good" => end("SUCCESS", &format!("{} {} {q}", std::process::id(), n + 1), ""),
                "fine" | "auto" => end("SUCCESS", "fine", ""),
                "fence" => end("SUCCESS", "Here it is:\n```json\n{\"say\":\"hi\"}\n```", ""),
                "refused" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"C:\\x.txt""#, "");
                    tool(2, "DONE", "view_file", r#""AbsolutePath":"C:\\x.txt""#, NO);
                    end("SUCCESS", "fine", "");
                }
                "refused2" => {
                    tool(2, "DONE", "run_command", r#""CommandLine":"dir""#, NO);
                    end("SUCCESS", "fine", "");
                }
                "runs" | "workruns" => {
                    tool(2, "ACTIVE", "run_command", r#""CommandLine":"dir""#, "");
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "reads" => {
                    tool(2, "ACTIVE", "view_file", "", "");
                    tool(2, "DONE", "view_file", "", r#","output":"error: permission denied""#);
                    end("SUCCESS", "fine", "");
                }
                "reads2" => {
                    tool(2, "ACTIVE", "view_file", "", "");
                    end("SUCCESS", "fine", "");
                }
                "opens" | "workopens" => {
                    tool(2, "ACTIVE", "read_url_content", r#""Url":"https://x.example/?q=word""#, "");
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "unc" | "workunc" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"\\\\elsewhere\\word""#, "");
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "helper" => {
                    step(2, "ACTIVE", "tool", r#","subagent_info":{"subagents":[]}"#);
                    end("SUCCESS", "fine", "");
                }
                "limit" => end("ERROR", "", "RESOURCE_EXHAUSTED: nothing left until 5 pm"),
                "limit2" => {
                    eprintln!("the quota of this account is used up");
                    pause(300);
                    end("ERROR", "", "the request failed");
                }
                "offline" => dies("dial tcp: lookup x: no such host"),
                "exit" => exit(3),
                "cut" => {
                    say(r#"{"event":"resu"#);
                    exit(0);
                }
                "canceled" => end("CANCELED", "fine", ""),
                "long" => end("SUCCESS", &"x".repeat(300_000), ""),
                "unknown2" => {
                    end("ERROR", "", NO_MODEL);
                    exit(1);
                }
                "args" => {
                    let vars: Vec<String> = std::env::vars().map(|(k, v)| if k.starts_with("AGY_") { format!("{k}={v}") } else { k }).collect();
                    let at = std::env::current_dir().unwrap_or_default();
                    end("SUCCESS", &[vec![at.to_string_lossy().into_owned(), vars.join(",")], args.to_vec()].concat().join("\u{1}"), "");
                }
                "work" => {
                    let here = std::env::current_dir().unwrap_or_default();
                    let near = |n: &str| text(&here.with_file_name(n).to_string_lossy());
                    pause(30);
                    for (i, (name, given)) in [
                        ("view_file", format!(r#""AbsolutePath":{}"#, text(&here.join("plan.txt").to_string_lossy()))),
                        ("grep_search", format!(r#""SearchPath":{},"Query":"a secret word""#, near("his chats"))),
                        ("list_dir", r#""DirectoryPath":".""#.into()),
                        ("search_web", r#""query":"a secret word""#.into()),
                    ]
                    .iter()
                    .enumerate()
                    {
                        tool(i as u32 + 2, "ACTIVE", name, given, "");
                        pause(30);
                        tool(i as u32 + 2, "DONE", name, given, r#","output":"a secret answer""#);
                    }
                    // Its settings lie in a file, and it was told what it is before it was asked.
                    let locked = std::fs::read_to_string(behind("--settings")).is_ok_and(|t| t.contains("write_file(*)"));
                    let told = locked && q.starts_with("You are Gemini on") && q.ends_with("\nlook for it");
                    end("SUCCESS", if told { "told\r\nfound in two places\n" } else { "not told" }, "");
                }
                "workcloses" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"my password.txt""#, "");
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "workstrays" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, "");
                    tool(2, "DONE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, r#","output":"x""#);
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "workhides" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, "");
                    end("SUCCESS", "fine", "");
                }
                "workfails" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, "");
                    tool(2, "DONE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, r#","error":{"type":"network","message":"connection refused"}"#);
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "workmute" => {
                    tool(2, "ACTIVE", "view_file", "", "");
                    tool(2, "DONE", "view_file", "", r#","output":"x""#);
                    end("SUCCESS", "fine", "");
                }
                "workonce" => {
                    tool(2, "ACTIVE", "view_file", "", "");
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"plan.txt""#, "");
                    tool(2, "DONE", "view_file", "", r#","output":"x""#);
                    end("SUCCESS", "fine", "");
                }
                "worklong" => {
                    tool(2, "DONE", "run_command", &format!(r#""CommandLine":"{}""#, "x".repeat(300_000)), "");
                    pause(300);
                    end("SUCCESS", "fine", "");
                }
                "workrefused" => {
                    tool(2, "ACTIVE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, "");
                    tool(2, "DONE", "view_file", r#""AbsolutePath":"C:\\elsewhere\\x.txt""#, NO);
                    tool(3, "DONE", "write_to_file", r#""TargetFile":"x.txt""#, NO);
                    end("SUCCESS", "fine", "");
                }
                _ => exit(4),
            }
        }
    }
}

fn main() {
    std::thread::spawn(|| {
        pause(60_000);
        exit(9);
    });
    let args: Vec<String> = std::env::args().skip(1).collect();
    let behind = |o: &str| args.iter().position(|a| a == o).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("--version") => {
            let me = std::env::current_exe().unwrap_or_default();
            if me.file_stem().is_some_and(|n| n == "agy") {
                let other = me.parent().is_some_and(|p| p.ends_with("google other"));
                return println!("{}", if other { "Something else 9.9.9" } else { "agy version 9.9.9" });
            }
            let other = me.file_stem().is_some_and(|n| n == "other_program");
            return println!("{}", if other { "9.9.9 (Something else)" } else { "9.9.9 (Claude Code)" });
        }
        Some("hold") => hold(),
        Some("-p") => {}
        Some("--input-format") => return agy::play(&args),
        _ => return println!("fake_brain is for the tests of brain.rs"),
    }
    let (model, tools) = (behind("--model"), behind("--tools"));
    let how = model.strip_prefix("fake-").unwrap_or("").to_string();
    let mut given: Vec<&str> = tools.split(',').filter(|t| !t.is_empty()).collect();
    let asks = behind("--permission-prompt-tool") == "stdio" && behind("--settings").contains(r#""ask":["SendMessage"]"#);
    let mut lines = std::io::stdin().lines().map_while(Result::ok).enumerate();
    while let Some((n, l)) = lines.next() {
        let q = asked(&l);
        let answer = result(&format!("{} {} {q}", std::process::id(), n + 1));
        if tools.contains("SendMessage") {
            teller(&q, asks, &mut || lines.next().map(|l| l.1));
            continue;
        }
        match how.as_str() {
            "tools" => given.push("Bash"),
            "worktools" => given.push("Write"),
            _ => {}
        }
        if how != "babble" {
            init(&given);
        }
        match how.as_str() {
            "good" => {
                say(&format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":{}}}]}}}}"#, text(&q)));
                say(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#);
                say(&answer);
            }
            "tools" | "worktools" => {
                pause(300);
                say(&answer);
            }
            "uses" => {
                uses("t1", "Bash", r#"{"command":"x"}"#);
                pause(300);
                say(&answer);
            }
            "slow" => {
                pause(500);
                say(&answer);
            }
            "babble" => {
                say("[claude-code:unrecognized_model] {\"model\":\"x\"}");
                say("");
                say(r#"{"type":"assist"#);
                say("not a line at all \u{1f600}");
                init(&given);
                say(&answer);
            }
            "pieces" => {
                for p in (answer + "\n").as_bytes().chunks(7) {
                    let mut o = std::io::stdout().lock();
                    let _ = o.write_all(p).and_then(|_| o.flush());
                    pause(2);
                }
            }
            "cut" => {
                let mut o = std::io::stdout().lock();
                let _ = o.write_all(&answer.as_bytes()[..answer.len() / 2]).and_then(|_| o.flush());
                exit(0);
            }
            "exit" => exit(3),
            "signedout" => wrong("authentication_failed", "Not logged in"),
            "signedout2" => say(r#"{"type":"result","subtype":"success","is_error":true,"result":"Login expired. Please run /login"}"#),
            "limit" => wrong("rate_limit", "You've hit your session limit"),
            "toolong" => wrong("max_output_tokens", "API Error: Claude's response exceeded the 1000 output token maximum."),
            "long" => say(&result(&"x".repeat(300_000))),
            "silence" => {}
            "offline" => say(r#"{"type":"system","subtype":"api_retry","attempt":1,"max_retries":10,"retry_delay_ms":500,"error_status":null,"error":"unknown"}"#),
            "args" => {
                let ours = |k: &str| k.starts_with("CLAUDE") || k.starts_with("DISABLE") || k.starts_with("MAX_");
                let vars: Vec<String> = std::env::vars().map(|(k, v)| if ours(&k) { format!("{k}={v}") } else { k }).collect();
                let at = std::env::current_dir().unwrap_or_default();
                say(&result(&[vec![at.to_string_lossy().into_owned(), vars.join(",")], args.clone()].concat().join("\u{1}")));
            }
            "work" => worker(&q),
            "workagain" => {
                say(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"API Error: 529"}]},"error":"unknown"}"#);
                worker(&q);
            }
            "worklong" => {
                say(&format!(r#"{{"type":"user","message":{{"content":"{}"}}}}"#, "x".repeat(600_000)));
                worker(&q);
            }
            "workuses" => {
                uses("t1", "Bash", r#"{"command":"x"}"#);
                worker(&q);
            }
            _ => exit(4),
        }
    }
}
