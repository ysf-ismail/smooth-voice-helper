//! Stands in for `dlltool`, which wants an assembler that is not in this toolset. rustc asks for an import library
//! (`-d x.def -D name.dll -l out.lib`); the linker that comes with Rust can write one by itself.
use std::process::{exit, Command};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| {
        eprintln!("dlltool stand-in: {flag} is missing in {args:?}");
        exit(2)
    });
    let (def, dll, lib) = (value("-d"), value("-D"), value("-l"));
    let list = std::fs::read_to_string(&def).expect("the .def file");
    let named = format!("{def}.named.def");
    std::fs::write(&named, format!("LIBRARY \"{dll}\"\n{list}")).expect("a .def file with the name in it");
    let linker = std::env::var("SMOOTH_LLD_LINK").expect("SMOOTH_LLD_LINK");
    let r = Command::new(linker).args(["/lib".into(), format!("/def:{named}"), format!("/out:{lib}"), "/machine:x64".into()]).status().expect("lld-link");
    if !r.success() || !std::path::Path::new(&lib).exists() {
        eprintln!("dlltool stand-in: no library for {dll}");
        exit(1);
    }
}
