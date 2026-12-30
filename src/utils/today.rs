use dioxus::prelude::*;

/// The user's local date, as of the last time `today()` ran (read by the overdue highlight).
pub static TODAY: GlobalSignal<String> = Signal::global(String::new);

/// The user's local date as `YYYY-MM-DD`, read fresh so a window left open overnight stays right
/// the next time rows load. Empty if the webview can't say (relative date filters then do nothing).
pub async fn today() -> String {
    let js = "const d = new Date(); const p = n => String(n).padStart(2, '0'); dioxus.send(d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()))";
    let t = document::eval(js).recv::<String>().await.unwrap_or_default();
    if *TODAY.peek() != t {
        *TODAY.write() = t.clone();
    }
    t
}
