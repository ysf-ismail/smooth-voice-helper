//! gcc looks for a linker called `ld` in the folder of `-B`. This one hands everything to the linker of LLVM next to it:
//! the old one puts the imports of one DLL into several tables when they come from several libraries, and Windows then
//! fills in only the first. gcc also
//! - passes on its own word for choosing a linker, which that one does not know,
//! - counts on the old one to know where the libraries of the toolset are,
//! - writes long lists into a file (`@file`) with `\` before every space and `\`, which that one reads differently.
use std::process::{exit, Command};

/// The words of a list file, as gcc writes them.
fn words(text: &str) -> Vec<String> {
    let (mut out, mut word, mut inside, mut quote) = (vec![], String::new(), false, None);
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match (c, quote) {
            ('\\', q) if q != Some('\'') => {
                word.extend(it.next());
                inside = true;
            }
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => {
                quote = Some(c);
                inside = true;
            }
            (c, None) if c.is_whitespace() => {
                if inside {
                    out.push(std::mem::take(&mut word));
                }
                inside = false;
            }
            _ => {
                word.push(c);
                inside = true;
            }
        }
    }
    if inside {
        out.push(word);
    }
    out
}

fn expand(args: Vec<String>, out: &mut Vec<String>) {
    for a in args {
        match a.strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()) {
            Some(text) => expand(words(&text), out),
            None if a.starts_with("-fuse-ld") => {}
            None => out.push(a),
        }
    }
}

/// As Windows programs read it: a `\` only counts before a quote.
fn quoted(a: &str) -> String {
    let mut s = String::from("\"");
    let mut slashes = 0;
    for c in a.chars() {
        if c == '"' {
            s.push_str(&"\\".repeat(slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        s.push(c);
    }
    s.push_str(&"\\".repeat(slashes));
    s + "\""
}

fn main() {
    let lld = std::env::current_exe().expect("own path").with_file_name("ld.lld.exe");
    let libs = lld.ancestors().nth(3).expect("toolset").join("lib").join("self-contained");
    let mut args = vec![];
    expand(std::env::args().skip(1).collect(), &mut args);
    args.extend(["-L".to_string(), libs.to_string_lossy().into_owned()]);
    let list = std::env::temp_dir().join(format!("smooth-ld-{}.txt", std::process::id()));
    std::fs::write(&list, args.iter().map(|a| quoted(a)).collect::<Vec<_>>().join("\n")).expect("list file");
    let r = Command::new(&lld).arg(format!("@{}", list.display())).status();
    let _ = std::fs::remove_file(&list);
    exit(r.expect("ld.lld").code().unwrap_or(1));
}
