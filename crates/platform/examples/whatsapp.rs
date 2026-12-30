//! Which parts of WhatsApp Web the bar finds, in a browser where it is open already as the tab in front. It opens, types and
//! presses nothing, and prints only how many of each part there are: no name and no text.
//!
//!   whatsapp              in the one that Windows opens pages with
//!   whatsapp <browser>    in another one, by its name
//!
//! With a chat open it should say: one search box, one box for a text that can be read, one picture at the head. "Send
//! buttons" is 0 until something is typed.
fn main() {
    for line in smooth_platform::whatsapp::look(&std::env::args().nth(1).unwrap_or_default()) {
        println!("{line}");
    }
}
