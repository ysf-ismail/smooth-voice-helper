//! Prints what Pilot would send of a window. It only reads: nothing is pressed, typed or brought to the front, and nothing goes out.
//!
//! pilot_see <part of a window title>
//! pilot_see --pages <beginning of a window title>   only what its pages say of themselves, and nothing of what is on them
use smooth_core::pilot::list::list;
use smooth_core::pilot::{in_box, may_picture, pictured, Real};
use smooth_platform::pilot::see::{pages, titled, Eyes};
use std::time::Instant;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Some(part) = std::env::args().nth(1) else { return println!("The way to call it stands at the top of pilot_see.rs.") };
    let eyes = Eyes::new().expect("UI Automation");
    if part == "--pages" {
        let begin = std::env::args().nth(2).unwrap_or_default();
        let Some(w) = titled(&begin).filter(|w| !begin.is_empty() && smooth_platform::wins::title(*w).starts_with(&begin)) else { return println!("There is no window whose title begins like this.") };
        // A page builds what can be read only after it was asked for once.
        let _ = pages(&eyes, w);
        std::thread::sleep(std::time::Duration::from_millis(700));
        return pages(&eyes, w).iter().for_each(|l| println!("{l}"));
    }
    let Some(w) = titled(&part) else { return println!("There is no window with this in its title.") };
    let since = Instant::now();
    match eyes.look(w, true) {
        Ok(s) => {
            let took = since.elapsed();
            println!("{}\n\n{} things in {} ms. A picture may be taken: {}.", list(&s.look).text, s.look.things.len(), took.as_millis(), may_picture(&s.look));
            println!("The folder that is open: {:?}, of it is marked: {:?}.", s.look.folder, s.look.marked);
            println!("One is taken here: {}. The window is at {:?}. The canvas: {:?}.", pictured(&s.look).is_some(), s.look.place, s.look.canvas.as_ref().map(|t| (&t.name, t.place)));
            if s.look.exe.to_lowercase().ends_with("excel.exe") {
                println!("Excel itself has {}.", if s.look.book.is_empty() { "not answered, so nothing is known of its cells" } else { "answered" });
            }
        }
        Err(e) => println!("Not read: {e:?}"),
    }
    if let Ok(s) = eyes.look(w, false) {
        for t in s.look.things.iter().filter(|t| in_box(&s.look, t)) {
            println!("The box for a name belongs to {}.", match &t.real {
                Some(Real::Folder(_)) => "a folder".to_string(),
                Some(Real::File(e)) => format!("a file that ends with \"{e}\""),
                None => "something unknown".into(),
            });
        }
    }
}
