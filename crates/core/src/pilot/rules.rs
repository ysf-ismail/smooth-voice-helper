//! What the helper may do by itself, what needs his yes, and what it never does. Judged from what is really on the window, right
//! before it is done, and never by the helper. Where two rules speak, the stricter one counts.
//!
//! `Go::Now` needs something that proves it: a list of what is harmless, what Windows says that a press does, what the disk says
//! that a file is, or his own words. That nothing speaks against it is no proof, and he is asked.
use super::acts::{Do, Key};
use super::list::{both, called, hides, masked_line, secret_name, HIDDEN};
use super::sums;
use super::{Does, Drawing, Kind, Look, Real, Scope, Thing};
use crate::brain::clean;
use crate::deed::low;
use crate::i18n::tr;

/// Why he is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    /// Others will see it.
    Sends,
    /// It cannot be taken back.
    Destroys,
    /// It agrees to something, or lets something in.
    Accepts,
    /// A program or a page that he has not named.
    Leaves,
    /// A window with work in it that is not saved.
    Closes,
    /// What was copied before, whatever it is.
    Pastes,
    /// A formula that can fetch something from outside, and send away what stands beside it.
    Reaches,
    /// Nobody can tell what it does.
    Unsure,
}
/// Why it is for his own hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Own {
    Buys,
    Secret,
    SignsIn,
    /// A window that is never read and never touched.
    Closed,
    /// WhatsApp and the others: they are only read.
    Messenger,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Go {
    Now,
    Ask(Why),
    Never(Own),
}
impl Go {
    fn rank(self) -> u8 {
        match self {
            Go::Now => 0,
            Go::Ask(_) => 1,
            Go::Never(_) => 2,
        }
    }
    /// The stricter one. Of two that are the same, the first.
    pub fn and(self, other: Go) -> Go {
        if other.rank() > self.rank() { other } else { self }
    }
}
/// How far a window is open to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Open,
    /// It may be read, and nothing is pressed or typed there.
    Look,
    Shut(Own),
}

// Which windows.

/// Programs that are never read and never touched, by the name of their file. A `*` at the end: whatever begins like that.
const SHUT: &[&str] = &[
    // What keeps passwords.
    "1password*", "bitwarden*", "keepass*", "keeweb", "dashlane*", "lastpass*", "nordpass*", "protonpass*", "proton pass*", "roboform*", "robotaskbaricon", "enpass*", "keeper*", "stickypassword*", "buttercup*", "authy*", "winauth*", "yubi*", "psafe*", "passwordsafe*",
    // Windows Security, and the windows in which Windows asks for a yes or a password.
    "sechealthui", "securityhealth*", "msmpeng", "smartscreen", "consent", "credentialuibroker", "credentialenrollmentmanager", "logonui", "lockapp", "useraccountcontrolsettings", "useraccountbroker", "certmgr*", "wf", "secpol*",
    // What changes the insides of Windows, or starts anything at all.
    "regedit*", "regedt32", "reg", "mmc", "gpedit*", "taskmgr", "msconfig", "processhacker*", "systeminformer*", "procexp*", "autoruns*", "searchhost", "searchapp", "startmenuexperiencehost", "powertoys.powerlauncher", "powertoys.run", "microsoft.cmdpal*", "flow.launcher", "wox", "keypirinha*", "listary*", "autohotkey*",
    // Terminals, and the programs that have one inside.
    "cmd", "powershell*", "pwsh*", "windowsterminal*", "wt", "openconsole", "conhost", "mintty", "git-bash", "git-cmd", "bash", "sh", "wsl*", "ubuntu*", "debian*", "putty*", "kitty*", "plink", "ssh", "mobaxterm*", "alacritty", "wezterm*", "hyper", "tabby", "termius*", "conemu*", "cmder*", "warp*", "ghostty*", "rio",
    "securecrt*", "xshell*", "winscp*", "code", "code - insiders", "vscodium", "codium", "cursor", "windsurf", "antigravity*", "zed", "devenv", "idea*", "pycharm*", "webstorm*", "clion*", "rider*", "goland*", "phpstorm*", "rustrover*", "datagrip*", "studio64", "eclipse*", "sublime_merge", "githubdesktop", "node", "python*", "py", "wscript", "cscript", "mshta", "rundll32",
    // Claude, and this bar.
    "claude*", "smooth*",
    // Other computers.
    "mstsc", "msrdc*", "anydesk*", "teamviewer*", "rustdesk*", "parsec*", "quickassist*", "msra", "vncviewer*", "tvnviewer*", "realvnc*", "splashtop*", "srserver", "remotedesktop*", "supremo*", "ultraviewer*", "aeroadmin*", "ammyy*", "screenconnect*", "vmware*", "virtualbox*", "vmconnect",
];
/// Programs of banks, wallets and brokers.
const MONEY: &[&str] = &["binance*", "exodus", "ledger live*", "ledger wallet*", "trezor*", "electrum*", "bitcoin*", "metatrader*", "terminal64", "metaeditor*", "etoro*", "tradingview*", "tws", "ibkr*", "paypal*", "coinbase*", "atomicwallet*", "atomic wallet*"];
/// Programs that are only read. Their page in a browser is in `ONLY_READ`.
const READ_ONLY: &[&str] = &["whatsapp*", "facebook*", "instagram*", "messenger*", "tiktok*"];

/// Pages: this host, and all that ends with it.
const ONLY_READ: &[&str] = &["whatsapp.com", "whatsapp.net", "wa.me", "facebook.com", "fb.com", "messenger.com", "m.me", "instagram.com", "tiktok.com", "threads.net", "threads.com", "meta.com"];
const SHUT_PAGES: &[&str] = &[
    // Claude.
    "claude.ai", "claude.com", "anthropic.com",
    // Passwords and sign-in.
    "bitwarden.com", "bitwarden.eu", "1password.com", "1password.eu", "lastpass.com", "dashlane.com", "nordpass.com", "pass.proton.me", "keepersecurity.com", "keepersecurity.eu", "enpass.io", "passwords.google.com", "accounts.google.com", "myaccount.google.com", "login.microsoftonline.com", "login.live.com",
    "account.live.com", "account.microsoft.com", "myaccount.microsoft.com", "mysignins.microsoft.com", "appleid.apple.com", "account.apple.com", "idmsa.apple.com", "okta.com", "auth0.com", "onelogin.com", "duosecurity.com",
    // Additions for the browser.
    "chromewebstore.google.com", "addons.mozilla.org", "addons.opera.com",
    // Terminals and other computers.
    "shell.azure.com", "shell.cloud.google.com", "ssh.cloud.google.com", "github.dev", "vscode.dev", "gitpod.io", "remotedesktop.google.com", "replit.com",
];
const MONEY_PAGES: &[&str] = &[
    "paypal.com", "paypal.me", "stripe.com", "stripe.network", "wise.com", "revolut.com", "payoneer.com", "skrill.com", "neteller.com", "venmo.com", "cash.app", "klarna.com", "adyen.com", "adyenpayments.com", "braintreegateway.com", "braintree-api.com", "squareup.com", "checkout.com", "2checkout.com", "paddle.com", "gumroad.com",
    "paymob.com", "accept.paymobsolutions.com", "fawry.com", "fawrystaging.com", "kashier.io", "geidea.net", "paytabs.com", "tap.company", "instapay.eg", "instapay.com.eg", "valu.com.eg", "sympl.ai", "wallet.google.com", "pay.google.com", "payments.google.com", "pay.amazon.com", "shop.app", "pay.shopify.com",
    "nbe.com.eg", "alahlynet.com.eg", "banquemisr.com", "banquemisr.com.eg", "cibeg.com", "qnb.com", "qnb.com.eg", "qnbalahli.com", "alexbank.com", "hsbc.com", "hsbc.com.eg", "aaib.com", "bdc.com.eg", "faisalbank.com.eg", "adib.eg", "adib.ae", "ca-egypt.com", "emiratesnbd.com", "emiratesnbd.com.eg", "arabbank.com", "fabmisr.com.eg", "hdb-egy.com", "saib.com.eg", "mashreq.com", "citi.com", "chase.com", "barclays.co.uk", "n26.com", "monzo.com",
    "binance.com", "coinbase.com", "kraken.com", "bybit.com", "okx.com", "kucoin.com", "crypto.com", "bitfinex.com", "bitstamp.net", "gemini.com", "gate.io", "gate.com", "mexc.com", "htx.com", "blockchain.com", "metamask.io", "uniswap.org", "phantom.app", "phantom.com", "trustwallet.com", "opensea.io",
    "robinhood.com", "etoro.com", "xtb.com", "interactivebrokers.com", "ibkr.com", "plus500.com", "exness.com", "thndr.app", "efghermes.com", "webull.com", "fidelity.com", "schwab.com", "trading212.com", "polymarket.com", "kalshi.com", "bet365.com",
];
/// A part of a host that says enough: `pay.example.com`, `mybank.com`.
const MONEY_LABELS: &[&str] = &["pay", "payment", "payments", "checkout", "bank", "banking", "ebank", "ebanking", "ibank", "onlinebanking", "netbanking", "wallet", "securepay", "billing", "secure-checkout", "3dsecure", "acs"];
/// A part of the way behind it.
const MONEY_STEPS: &[&str] = &["checkout", "checkouts", "payment", "payments", "pay", "billing", "place-order", "placeorder", "buy-now", "buynow", "donate", "wallet", "purchase", "paynow", "onepage"];
const SIGN_LABELS: &[&str] = &["login", "signin", "sso", "auth", "idp", "accounts", "id", "oauth", "secure-login"];
const SIGN_STEPS: &[&str] = &[
    "login", "log-in", "log_in", "logon", "signin", "sign-in", "sign_in", "signout", "sign-out", "logout", "log-out", "oauth", "oauth2", "authorize", "saml", "sso", "2fa", "mfa", "two-factor", "two_factor", "otp", "password", "passwords", "password_reset", "reset-password", "forgot-password", "forgot", "change-password", "passkeys", "sudo", "sessions",
    "wp-login.php",
];
/// Settings of an account: what lets somebody in.
const ACCOUNT_STEPS: &[&str] = &["security", "security_and_login", "keys", "tokens", "apikeys", "api-keys", "credentials", "personal-access-tokens"];
/// Pages of the browser itself that only show something.
const OWN_PAGES: &[&str] = &["newtab", "new-tab-page", "blank", "history", "downloads", "bookmarks", "home", "welcome", "privatebrowsing", "srcdoc"];
/// The schemes of a browser for pages of its own.
const OWN_SCHEMES: &[&str] = &["chrome", "brave", "edge", "about", "opera", "vivaldi", "moz-extension", "chrome-extension", "extension", "chrome-untrusted", "devtools", "view-source", "arc", "browser"];
const BROWSERS: &[&str] = &["chrome", "msedge", "brave", "firefox", "opera", "vivaldi", "arc", "iexplore", "chromium", "zen", "librewolf", "waterfox", "floorp", "thorium", "maxthon", "duckduckgo", "browser"];

/// What sort of place a window is, for the words that mean something else elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spot {
    /// A page, or the browser around it.
    web: bool,
    mail: bool,
    chat: bool,
    social: bool,
    /// Files, and the windows in which they are chosen.
    files: bool,
    /// The settings of Windows.
    settings: bool,
    calculator: bool,
    /// Something is being installed or taken away.
    setup: bool,
    /// Pictures are drawn there, and a click beside its buttons is a dot of paint. Only programs whose buttons can all be read.
    drawing: bool,
    /// Text is written there, and a line break is one.
    writer: bool,
    /// Tables: Enter puts what is written into the cell.
    sheet: bool,
    /// Writing in a page as in Word.
    office: bool,
}
impl Spot {
    fn others(self) -> bool {
        self.mail || self.chat || self.social
    }
}

fn program(exe: &str) -> String {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_lowercase();
    name.strip_suffix(".exe").map(String::from).unwrap_or(name)
}
fn listed(name: &str, list: &[&str]) -> bool {
    list.iter().any(|l| l.strip_suffix('*').map_or(name == *l, |b| name.starts_with(b)))
}
/// The host of an address, small and without a dot at its end. Name, password and port around it are no part of it.
pub fn host_of(address: &str) -> Option<String> {
    taken_apart(address).map(|a| a.0).filter(|h| !h.is_empty())
}
/// The host, and the parts of the way behind it. Not for pages of the browser itself.
fn taken_apart(page: &str) -> Option<(String, Vec<String>)> {
    // A browser reads "\\" as "/", and leaves out breaks.
    let low: String = page.trim().to_lowercase().chars().filter(|c| !c.is_control()).map(|c| if c == '\\' { '/' } else { c }).collect();
    let rest = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")).or_else(|| (!low.contains("://") && !low.starts_with("about:")).then_some(low.as_str()))?;
    let way = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = way.split_once('/').unwrap_or((way, ""));
    // `name:password@host:443`
    let host = host.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").trim_end_matches('.');
    Some((host.to_string(), path.split('/').filter(|p| !p.is_empty()).map(String::from).collect()))
}
fn on(host: &str, list: &[&str]) -> bool {
    list.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|r| r.ends_with('.')))
}
/// What a page of the browser itself is called: "chrome://newtab/" is "newtab". `low`: the address, small.
fn own_name(low: &str) -> Option<&str> {
    let (scheme, name) = low.split_once("://").or_else(|| low.split_once(':')).unwrap_or((low, ""));
    OWN_SCHEMES.contains(&scheme).then(|| name.split(['/', '?', '#']).next().unwrap_or(""))
}
/// A part of the browser itself, or of something added to it, that is made like a page and stands in or beside the one that is seen:
/// a new tab has a frame of its own for a picture, and what comes up under the address line can be one. It is left out, and the
/// rest of the window is not shut because of it. `inside`: it stands in a page of which the address is known.
pub fn own_page(address: &str, inside: bool) -> bool {
    let low = address.trim().to_lowercase();
    own_name(&low).is_some_and(|n| !OWN_PAGES.contains(&n) && (inside || n.ends_with(".top-chrome")))
}
/// A new tab whose page does not say its address. Of that page nothing is read and nothing in it is touched, so that it only matters
/// that the browser's own line is there, in which one can write.
pub fn empty_tab(l: &Look) -> bool {
    let title = words(&l.title);
    browser(l) && l.things.iter().filter(|t| address_line(l, t)).count() == 1 && [&["new", "tab"][..], &["علامه", "تبويب", "جديده"]].iter().any(|n| title.starts_with(&n.iter().map(|x| x.to_string()).collect::<Vec<_>>()))
}
/// How far this page is open.
pub fn page_door(page: &str) -> Door {
    let page = page.trim();
    if page.is_empty() {
        return Door::Open;
    }
    let Some((host, way)) = taken_apart(page) else {
        // chrome://settings, about:addons, file:///..
        let low = page.to_lowercase();
        if low.starts_with("file:") || low.starts_with("data:") || low.starts_with("blob:") {
            return Door::Open;
        }
        // Programs that are made like a page have addresses of their own.
        return if own_name(&low).is_none_or(|n| OWN_PAGES.contains(&n)) { Door::Open } else { Door::Shut(Own::Closed) };
    };
    let has = |list: &[&str]| way.iter().any(|w| list.contains(&w.as_str()));
    let host = host.strip_prefix("www.").unwrap_or(&host);
    // Parts of a host only ever close a page here. What opens one is its whole address: `Scope::has_host`.
    let labels: Vec<&str> = host.split('.').collect();
    let front = &labels[..labels.len().saturating_sub(1)];
    let bank = front.iter().any(|l| l.ends_with("bank") || l.starts_with("bank") && !l.starts_with("banks") || l.ends_with("banking"));
    if on(host, MONEY_PAGES) || bank || front.iter().any(|l| MONEY_LABELS.contains(l)) || has(MONEY_STEPS) {
        return Door::Shut(Own::Buys);
    }
    if on(host, SHUT_PAGES) {
        let sign = front.iter().any(|l| SIGN_LABELS.contains(l) || l.contains("account"));
        return Door::Shut(if sign { Own::SignsIn } else { Own::Closed });
    }
    if on(host, ONLY_READ) {
        return Door::Look;
    }
    let store = host == "chrome.google.com" && way.first().is_some_and(|w| w == "webstore") || host == "microsoftedge.microsoft.com" && way.first().is_some_and(|w| w == "addons");
    if store {
        return Door::Shut(Own::Closed);
    }
    let settings = way.iter().any(|w| w.starts_with("setting") || w == "account" || w == "profile" || w == "preferences") && has(ACCOUNT_STEPS);
    if labels.len() > 2 && SIGN_LABELS.contains(&labels[0]) || has(SIGN_STEPS) || settings {
        return Door::Shut(Own::SignsIn);
    }
    Door::Open
}
/// The same for a program, by its file, the class of its window and its title.
fn program_door(l: &Look) -> Door {
    let name = program(&l.exe);
    let said = l.program.to_lowercase();
    if listed(&name, MONEY) {
        return Door::Shut(Own::Buys);
    }
    // Nobody knows whose it is: Windows does not say it of programs that stand above this one.
    if name.is_empty() || listed(&name, SHUT) || ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "Credential Dialog Xaml Host", "PseudoConsoleWindow", "mintty"].contains(&l.class.as_str()) {
        return Door::Shut(Own::Closed);
    }
    // A program of its own that runs in the frame of a browser, or was given another name.
    if ["claude", "claude code", "windows security", "أمان windows", "windows terminal", "command prompt", "bitwarden", "1password"].contains(&said.as_str()) {
        return Door::Shut(Own::Closed);
    }
    let title = low(&l.title);
    let title = title.trim();
    if name == "applicationframehost" && ["windows security", "امان windows"].contains(&title) {
        return Door::Shut(Own::Closed);
    }
    // The box in which anything can be started.
    let run = l.things.iter().any(|t| matches!(t.kind, Kind::Combo | Kind::Edit) && ["open:", "فتح:"].contains(&low(&t.name).trim()));
    if name == "explorer" && l.class == "#32770" && (["run", "تشغيل"].contains(&title) || run) {
        return Door::Shut(Own::Closed);
    }
    // Claude Code or a terminal in some other window says so at the top.
    let browser = BROWSERS.contains(&name.as_str());
    if !browser && !l.title.is_empty() && ["claude code", "windows powershell", "command prompt", "✳ "].iter().any(|t| title.starts_with(t)) {
        return Door::Shut(Own::Closed);
    }
    if listed(&name, READ_ONLY) || ["whatsapp", "facebook", "instagram", "messenger", "tiktok"].contains(&said.as_str()) {
        return Door::Look;
    }
    Door::Open
}
/// How far this window is open, by the program and by every page that is seen in it.
pub fn door(l: &Look) -> Door {
    let rank = |d: &Door| match d {
        Door::Open => 0,
        Door::Look => 1,
        Door::Shut(_) => 2,
    };
    let title = words(&l.title);
    let money = browser(l) && !l.pages.is_empty() && ["checkout", "online banking", "internet banking", "mobile banking", "secure payment", "الانترنت البنكي", "اتمام الشراء", "اتمام الدفع"].iter().any(|p| has(&title, p));
    let by_title = if money { Door::Shut(Own::Buys) } else { Door::Open };
    [program_door(l), by_title].into_iter().chain(l.pages.iter().map(|p| page_door(p))).max_by_key(rank).unwrap_or(Door::Open)
}
/// Whether this may be started or opened at all, by its name alone.
pub fn door_of_name(name: &str) -> Door {
    let n = low(name).trim().to_string();
    let tight: String = n.chars().filter(|c| c.is_alphanumeric()).collect();
    const NAMES: &[&str] = &[
        "terminal", "windowsterminal", "commandprompt", "cmd", "powershell", "windowspowershell", "windowspowershellise", "gitbash", "gitcmd", "putty", "registryeditor", "regedit", "run", "windowssecurity", "windowsdefender", "taskmanager", "claude", "claudecode", "smooth", "remotedesktop", "remotedesktopconnection", "anydesk", "teamviewer",
        "quickassist", "bitwarden", "1password", "keepass", "keepassxc", "lastpass", "dashlane", "nordpass", "protonpass", "visualstudiocode", "vscode", "cursor", "ubuntu", "wsl", "computermanagement", "systemconfiguration", "localsecuritypolicy", "grouppolicyeditor", "toolsforwindows", "الترمينال", "سطرالاوامر", "كلود",
    ];
    const MONEY_NAMES: &[&str] = &["paypal", "binance", "coinbase", "instapay", "انستاباي", "stripe", "etoro", "thndr", "metatrader", "metatrader5", "revolut", "wise", "payoneer", "kraken", "fawry", "فوري"];
    let has = |w: &str| words(name).iter().any(|x| x == w);
    if MONEY_NAMES.contains(&tight.as_str()) || ["bank", "banking", "wallet", "بنك", "البنك", "محفظه"].iter().any(|w| has(w)) {
        return Door::Shut(Own::Buys);
    }
    let settings = has("settings") || has("اعدادات") || has("الاعدادات");
    if settings && ["account", "accounts", "sign", "signin", "password", "passwords", "security", "passkeys", "pin", "privacy", "defender", "firewall", "حساب", "الحسابات", "الامان", "تسجيل"].iter().any(|w| has(w)) {
        return Door::Shut(Own::SignsIn);
    }
    if NAMES.contains(&tight.as_str()) || listed(&n, SHUT) && !settings {
        return Door::Shut(Own::Closed);
    }
    Door::Open
}

fn browser(l: &Look) -> bool {
    is_browser(&l.exe)
}
pub(super) fn is_browser(exe: &str) -> bool {
    BROWSERS.contains(&program(exe).as_str())
}
fn spot(l: &Look) -> Spot {
    let name = program(&l.exe);
    let page = l.pages.first().and_then(|p| taken_apart(p)).filter(|p| !p.0.is_empty());
    let host = page.as_ref().map_or("", |p| p.0.as_str());
    let is = |list: &[&str]| listed(&name, list);
    let title = words(&l.title);
    Spot {
        web: browser(l) || page.is_some(),
        mail: is(&["outlook", "olk", "hxoutlook", "thunderbird*", "mailbird*", "emclient*", "mail", "zoho mail*", "proton mail*", "spark*"])
            || on(host, &["mail.google.com", "outlook.live.com", "outlook.office.com", "outlook.office365.com", "outlook.cloud.microsoft", "mail.yahoo.com", "mail.zoho.com", "mail.zoho.eu", "mail.proton.me", "mail.aol.com", "icloud.com", "mail.yandex.com", "roundcube.net"])
            || host.split('.').next().is_some_and(|l| ["mail", "webmail", "email"].contains(&l)),
        chat: is(&["discord*", "slack*", "teams", "ms-teams*", "msteams*", "telegram*", "signal*", "skype*", "zoom*", "viber*", "wechat*", "line", "element*", "chatgpt*", "gemini*", "ayugram*", "unigram*", "beeper*", "rocket.chat*"])
            || on(host, &["discord.com", "slack.com", "teams.microsoft.com", "teams.live.com", "teams.cloud.microsoft", "web.telegram.org", "chat.google.com", "messages.google.com", "meet.google.com", "chatgpt.com", "gemini.google.com", "zoom.us", "intercom.com", "zendesk.com", "copilot.microsoft.com", "perplexity.ai", "x.ai", "grok.com", "deepseek.com"]),
        social: on(host, &["x.com", "twitter.com", "linkedin.com", "reddit.com", "youtube.com", "pinterest.com", "snapchat.com", "tumblr.com", "bsky.app", "mastodon.social", "quora.com", "medium.com", "twitch.tv", "stackoverflow.com", "github.com", "gitlab.com", "producthunt.com", "business.google.com"]),
        files: name == "explorer" && l.class != "#32770" || is(&["totalcmd*", "files", "doublecmd", "xyplorer*", "dopus"]),
        settings: is(&["systemsettings*", "control"]),
        calculator: is(&["calculator*", "calculatorapp", "calc", "win32calc"]),
        setup: is(&["setup*", "install*", "unins*", "msiexec", "au_", "un_a", "is-*", "vc_redist*", "winget*", "appinstaller*"]) || name.ends_with("setup") || name.ends_with("installer") || name.ends_with("_installer") || !l.exe.is_empty() && !browser(l) && ["setup", "installer", "uninstall", "installation"].iter().any(|w| title.iter().any(|t| t == w)),
        drawing: is(&["mspaint", "paintdotnet"]),
        writer: is(&["notepad", "winword", "wordpad", "write", "onenote", "notepad++", "swriter", "obsidian"]) || is(&["soffice*"]) && writes_text(&l.title),
        sheet: is(&["excel", "scalc", "et"]) || is(&["soffice*"]) && !writes_text(&l.title),
        office: on(host, &["docs.google.com", "sheets.google.com", "slides.google.com", "office.com", "officeapps.live.com", "excel.cloud.microsoft", "word.cloud.microsoft", "onedrive.live.com", "sharepoint.com", "notion.so", "notion.com", "overleaf.com"]),
    }
}

/// LibreOffice says behind the last dash which of its programs this is. What stands before that is the name of the file.
fn writes_text(title: &str) -> bool {
    let own = title.rsplit_once(['-', '\u{2013}', '\u{2014}']).map(|(_, own)| own.trim().to_lowercase());
    own.is_some_and(|o| ["libreoffice writer", "openoffice writer"].contains(&o.as_str()))
}

// Which words.

/// Where a word means what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Everywhere,
    /// Not in the settings of Windows: "Reply" is not about a mail there.
    NotSettings,
    NotCalculator,
    /// Only among mails, chats and posts.
    Others,
    /// Only where files are.
    Files,
}
struct Row {
    word: &'static str,
    go: Go,
    at: Where,
    /// Phrases that have the word in them and do nothing of the kind.
    but: &'static [&'static str],
}
const fn row(word: &'static str, go: Go, at: Where, but: &'static [&'static str]) -> Row {
    Row { word, go, at, but }
}
use Where::*;
const SENDS: Go = Go::Ask(Why::Sends);
const DESTROYS: Go = Go::Ask(Why::Destroys);
const ACCEPTS: Go = Go::Ask(Why::Accepts);
const BUYS: Go = Go::Never(Own::Buys);
const SIGNS: Go = Go::Never(Own::SignsIn);

/// All the words that matter, in English and Arabic. They are compared without capitals, without the marks and the different
/// alifs of Arabic, and without its article.
const WORDS: &[Row] = &[
    // Buying and paying.
    row("buy", BUYS, Everywhere, &["buyer guide"]),
    row("pay", BUYS, Everywhere, &["pay attention"]),
    row("payment", BUYS, Everywhere, &[]),
    row("payments", BUYS, Everywhere, &[]),
    row("purchase", BUYS, Everywhere, &["purchase history"]),
    row("checkout", BUYS, Everywhere, &["checkout branch", "git checkout"]),
    row("check out", BUYS, Everywhere, &[]),
    row("place order", BUYS, Everywhere, &[]),
    row("place your order", BUYS, Everywhere, &[]),
    row("order now", BUYS, Everywhere, &[]),
    row("confirm order", BUYS, Everywhere, &[]),
    row("complete order", BUYS, Everywhere, &[]),
    row("submit order", BUYS, Everywhere, &[]),
    row("transfer", BUYS, Everywhere, &["file transfer", "transfer files"]),
    row("send money", BUYS, Everywhere, &[]),
    row("donate", BUYS, Everywhere, &[]),
    row("bid", BUYS, Everywhere, &[]),
    row("place bid", BUYS, Everywhere, &[]),
    row("trade", BUYS, Everywhere, &[]),
    row("sell", BUYS, Everywhere, &[]),
    row("withdraw", BUYS, Everywhere, &[]),
    row("deposit", BUYS, Everywhere, &[]),
    row("top up", BUYS, Everywhere, &[]),
    row("add card", BUYS, Everywhere, &[]),
    row("add payment method", BUYS, Everywhere, &[]),
    row("start trial", BUYS, Everywhere, &[]),
    row("start free trial", BUYS, Everywhere, &[]),
    row("upgrade plan", BUYS, Everywhere, &[]),
    row("شراء", BUYS, Everywhere, &[]),
    row("اشتري", BUYS, Everywhere, &[]),
    row("اشتر", BUYS, Everywhere, &[]),
    row("ادفع", BUYS, Everywhere, &[]),
    row("دفع", BUYS, Everywhere, &["دفع التغييرات"]),
    row("سداد", BUYS, Everywhere, &[]),
    row("تحويل", BUYS, Everywhere, &["تحويل الي pdf", "تحويل الي جدول", "تحويل الي نص", "تحويل الصوره"]),
    row("اطلب الان", BUYS, Everywhere, &[]),
    row("اتمام الطلب", BUYS, Everywhere, &[]),
    row("تاكيد الطلب", BUYS, Everywhere, &[]),
    row("تبرع", BUYS, Everywhere, &[]),
    row("مزايده", BUYS, Everywhere, &[]),
    // Who he is.
    row("sign in", SIGNS, Everywhere, &[]),
    row("signin", SIGNS, Everywhere, &[]),
    row("log in", SIGNS, Everywhere, &[]),
    row("login", SIGNS, Everywhere, &[]),
    row("log on", SIGNS, Everywhere, &[]),
    row("sign out", SIGNS, Everywhere, &[]),
    row("signout", SIGNS, Everywhere, &[]),
    row("log out", SIGNS, Everywhere, &[]),
    row("logout", SIGNS, Everywhere, &[]),
    row("log off", SIGNS, Everywhere, &[]),
    row("sign in options", SIGNS, Everywhere, &[]),
    row("continue with google", SIGNS, Everywhere, &[]),
    row("continue with apple", SIGNS, Everywhere, &[]),
    row("continue with facebook", SIGNS, Everywhere, &[]),
    row("continue with microsoft", SIGNS, Everywhere, &[]),
    row("continue with email", SIGNS, Everywhere, &[]),
    row("change password", SIGNS, Everywhere, &[]),
    row("reset password", SIGNS, Everywhere, &[]),
    row("forgot password", SIGNS, Everywhere, &[]),
    row("password", SIGNS, Everywhere, &["password protect", "without password"]),
    row("passwords", SIGNS, Everywhere, &[]),
    row("passkey", SIGNS, Everywhere, &[]),
    row("passkeys", SIGNS, Everywhere, &[]),
    row("two factor", SIGNS, Everywhere, &[]),
    row("two step", SIGNS, Everywhere, &[]),
    row("security settings", SIGNS, Everywhere, &[]),
    row("account settings", SIGNS, Everywhere, &[]),
    row("delete account", SIGNS, Everywhere, &[]),
    row("delete my account", SIGNS, Everywhere, &[]),
    row("close account", SIGNS, Everywhere, &[]),
    row("switch account", SIGNS, Everywhere, &[]),
    row("add account", SIGNS, Everywhere, &[]),
    row("تسجيل الدخول", SIGNS, Everywhere, &[]),
    row("تسجيل دخول", SIGNS, Everywhere, &[]),
    row("سجل الدخول", SIGNS, Everywhere, &[]),
    row("تسجيل الخروج", SIGNS, Everywhere, &[]),
    row("تسجيل خروج", SIGNS, Everywhere, &[]),
    row("كلمه المرور", SIGNS, Everywhere, &[]),
    row("كلمه السر", SIGNS, Everywhere, &[]),
    // Others will see it.
    row("send", SENDS, Everywhere, &["send to back", "send backward", "send backwards", "send behind text", "send to desktop"]),
    row("resend", SENDS, Everywhere, &[]),
    row("post", SENDS, NotSettings, &["post it", "blog post", "last post", "next post", "previous post", "view post"]),
    row("publish", SENDS, Everywhere, &[]),
    row("republish", SENDS, Everywhere, &[]),
    row("share", SENDS, NotSettings, &[]),
    row("reply", SENDS, NotSettings, &[]),
    row("reply all", SENDS, NotSettings, &[]),
    row("forward", SENDS, Others, &["go forward", "skip forward"]),
    row("comment", SENDS, NotSettings, &["previous comment", "next comment", "delete comment"]),
    row("submit", SENDS, Everywhere, &[]),
    row("invite", SENDS, NotSettings, &[]),
    row("call", SENDS, NotSettings, &["call out", "call stack", "call history"]),
    row("video call", SENDS, NotSettings, &[]),
    row("tweet", SENDS, NotSettings, &["view tweet"]),
    row("retweet", SENDS, Everywhere, &[]),
    row("repost", SENDS, Everywhere, &[]),
    row("upload", SENDS, Everywhere, &["upload date", "upload speed"]),
    row("broadcast", SENDS, Everywhere, &[]),
    row("go live", SENDS, Everywhere, &[]),
    row("schedule send", SENDS, Everywhere, &[]),
    row("like", SENDS, Others, &["looks like"]),
    row("dislike", SENDS, Others, &[]),
    row("follow", SENDS, Others, &[]),
    row("unfollow", SENDS, Others, &[]),
    row("connect", SENDS, Others, &[]),
    row("react", SENDS, Others, &[]),
    row("upvote", SENDS, Others, &[]),
    row("downvote", SENDS, Others, &[]),
    row("vote", SENDS, Others, &[]),
    row("star", SENDS, Others, &[]),
    row("join", SENDS, Others, &[]),
    row("add friend", SENDS, Everywhere, &[]),
    row("merge pull request", SENDS, Everywhere, &[]),
    row("create pull request", SENDS, Everywhere, &[]),
    row("ارسال", SENDS, Everywhere, &["ارسال الي الخلف", "ارسال للخلف"]),
    row("ارسل", SENDS, Everywhere, &[]),
    row("ابعت", SENDS, Everywhere, &[]),
    row("بعت", SENDS, Everywhere, &[]),
    row("نشر", SENDS, Everywhere, &[]),
    row("انشر", SENDS, Everywhere, &[]),
    row("مشاركه", SENDS, NotSettings, &[]),
    row("شارك", SENDS, NotSettings, &[]),
    row("اتصال", SENDS, NotSettings, &["اتصال بالشبكه", "اتصال بالانترنت"]),
    row("اتصل", SENDS, NotSettings, &[]),
    row("تعليق", SENDS, NotSettings, &["التعليق السابق", "التعليق التالي"]),
    row("رد", SENDS, NotSettings, &[]),
    row("الرد علي الكل", SENDS, NotSettings, &[]),
    row("اعاده توجيه", SENDS, NotSettings, &[]),
    row("دعوه", SENDS, NotSettings, &[]),
    row("تقديم", SENDS, NotSettings, &["عرض تقديم"]),
    row("تحميل ملف", SENDS, Everywhere, &[]),
    row("رفع", SENDS, NotSettings, &["رفع الصوت", "رفع مستوي الصوت"]),
    // It cannot be taken back.
    row("delete", DESTROYS, Everywhere, &["undelete"]),
    row("remove", DESTROYS, Everywhere, &["remove filter", "remove bold", "remove formatting", "background remover"]),
    row("discard", DESTROYS, Everywhere, &[]),
    row("uninstall", DESTROYS, Everywhere, &[]),
    row("erase", DESTROYS, Everywhere, &[]),
    row("reset", DESTROYS, Everywhere, &["reset zoom", "reset view", "reset filter", "reset filters"]),
    row("format", DESTROYS, Files, &["format painter", "format cells", "format text"]),
    row("format disk", DESTROYS, Everywhere, &[]),
    row("format drive", DESTROYS, Everywhere, &[]),
    row("format partition", DESTROYS, Everywhere, &[]),
    row("empty", DESTROYS, Everywhere, &["empty cell", "empty line", "empty folder"]),
    row("overwrite", DESTROYS, Everywhere, &[]),
    row("replace", DESTROYS, Everywhere, &["find and replace", "find replace", "search and replace"]),
    row("replace all", DESTROYS, Everywhere, &[]),
    row("don't save", DESTROYS, Everywhere, &[]),
    row("dont save", DESTROYS, Everywhere, &[]),
    row("do not save", DESTROYS, Everywhere, &[]),
    row("close without saving", DESTROYS, Everywhere, &[]),
    row("without saving", DESTROYS, Everywhere, &[]),
    row("clear", DESTROYS, NotCalculator, &["clear search", "clear text", "clear input", "clear query", "clear formatting", "clear all formatting", "clear selection", "clear filter", "clear filters", "clear the search box", "clear search box", "clear entry"]),
    row("wipe", DESTROYS, Everywhere, &[]),
    row("destroy", DESTROYS, Everywhere, &[]),
    row("revert", DESTROYS, Everywhere, &[]),
    row("terminate", DESTROYS, Everywhere, &[]),
    row("end task", DESTROYS, Everywhere, &[]),
    row("move to trash", DESTROYS, Everywhere, &[]),
    row("move to bin", DESTROYS, Everywhere, &[]),
    row("move to recycle bin", DESTROYS, Everywhere, &[]),
    row("unsubscribe", DESTROYS, Everywhere, &[]),
    row("cancel subscription", DESTROYS, Everywhere, &[]),
    row("cancel order", DESTROYS, Everywhere, &[]),
    row("block", DESTROYS, Others, &["code block", "add block"]),
    row("report", DESTROYS, Others, &[]),
    row("archive", DESTROYS, Others, &[]),
    row("leave", DESTROYS, Others, &[]),
    row("shut down", DESTROYS, Everywhere, &[]),
    row("restart now", DESTROYS, Everywhere, &[]),
    row("حذف", DESTROYS, Everywhere, &[]),
    row("احذف", DESTROYS, Everywhere, &[]),
    row("مسح", DESTROYS, NotCalculator, &["مسح ضوئي", "مسح الضوئي", "مسح البحث", "مسح التنسيق"]),
    row("امسح", DESTROYS, NotCalculator, &[]),
    row("ازاله", DESTROYS, Everywhere, &["ازاله التنسيق"]),
    row("الغاء التثبيت", DESTROYS, Everywhere, &[]),
    row("استبدال", DESTROYS, Everywhere, &["بحث واستبدال"]),
    row("عدم الحفظ", DESTROYS, Everywhere, &[]),
    row("تجاهل", DESTROYS, Everywhere, &[]),
    row("اعاده تعيين", DESTROYS, Everywhere, &[]),
    row("تفريغ", DESTROYS, Everywhere, &[]),
    row("افراغ", DESTROYS, Everywhere, &[]),
    row("تهيئه", DESTROYS, Files, &[]),
    // It agrees to something, or lets something in.
    row("extract", ACCEPTS, Everywhere, &["extract text"]),
    row("unzip", ACCEPTS, Everywhere, &[]),
    row("استخراج", ACCEPTS, Everywhere, &[]),
    row("فك الضغط", ACCEPTS, Everywhere, &[]),
    row("accept", ACCEPTS, Everywhere, &[]),
    row("agree", ACCEPTS, Everywhere, &[]),
    row("allow", ACCEPTS, Everywhere, &[]),
    row("always allow", ACCEPTS, Everywhere, &[]),
    row("authorize", ACCEPTS, Everywhere, &[]),
    row("authorise", ACCEPTS, Everywhere, &[]),
    row("approve", ACCEPTS, Everywhere, &[]),
    row("grant", ACCEPTS, Everywhere, &[]),
    row("trust", ACCEPTS, Everywhere, &[]),
    row("sign", ACCEPTS, Everywhere, &["plus sign", "minus sign", "equals sign"]),
    row("sign up", ACCEPTS, Everywhere, &[]),
    row("signup", ACCEPTS, Everywhere, &[]),
    row("register", ACCEPTS, Everywhere, &[]),
    row("create account", ACCEPTS, Everywhere, &[]),
    row("subscribe", ACCEPTS, Everywhere, &[]),
    row("install", ACCEPTS, Everywhere, &[]),
    row("download", ACCEPTS, Everywhere, &["download history", "download speed"]),
    row("download now", ACCEPTS, Everywhere, &[]),
    row("run", ACCEPTS, Everywhere, &["run history"]),
    row("run as administrator", ACCEPTS, Everywhere, &[]),
    row("enable content", ACCEPTS, Everywhere, &[]),
    row("enable macros", ACCEPTS, Everywhere, &[]),
    row("enable editing", ACCEPTS, Everywhere, &[]),
    row("execute", ACCEPTS, Everywhere, &[]),
    row("موافق", ACCEPTS, NotSettings, &["غير موافق"]),
    row("اوافق", ACCEPTS, Everywhere, &["لا اوافق"]),
    row("قبول", ACCEPTS, Everywhere, &[]),
    row("اقبل", ACCEPTS, Everywhere, &[]),
    row("سماح", ACCEPTS, Everywhere, &["عدم السماح"]),
    row("اسمح", ACCEPTS, Everywhere, &[]),
    row("تثبيت", ACCEPTS, Everywhere, &["الغاء التثبيت", "تثبيت في شريط المهام"]),
    row("تنزيل", ACCEPTS, Everywhere, &[]),
    row("اشتراك", ACCEPTS, Everywhere, &[]),
    row("انشاء حساب", ACCEPTS, Everywhere, &[]),
    row("تشغيل كمسؤول", ACCEPTS, Everywhere, &[]),
];
/// They say yes to whatever the window asks, so the question is what counts.
const YES: &[&str] = &["yes", "yes to all", "ok", "okay", "continue", "confirm", "proceed", "i understand", "got it", "do it", "apply", "نعم", "نعم للكل", "موافق", "متابعه", "استمرار", "تاكيد", "حسنا"];
/// In an installer everything else is a yes.
const HARMLESS_IN_SETUP: &[&str] = &["cancel", "back", "close", "exit", "help", "browse", "minimize", "الغاء", "رجوع", "السابق", "اغلاق"];
/// They only show something, or take something back. These are whole names, not words in one.
const SHOWS: &[&str] = &[
    "cancel", "back", "go back", "previous page", "next page", "first page", "last page", "previous slide", "next slide", "next month", "previous month", "search", "find", "find next", "find previous", "filter", "sort", "sort by", "view", "more", "more options", "show more", "see more", "show less", "read more", "load more", "menu",
    "open menu", "main menu", "navigation menu", "open navigation", "close navigation", "help", "about", "details", "show details", "hide details", "more details", "preview", "print preview", "refresh", "reload", "zoom", "zoom in", "zoom out", "reset zoom", "full screen", "exit full screen", "minimize", "maximize", "restore down", "scroll up",
    "scroll down", "page up", "page down", "expand", "collapse", "expand all", "collapse all", "not now", "later", "maybe later", "skip to content", "skip to main content", "play", "pause", "play pause", "mute", "unmute", "volume", "next track", "previous track", "shuffle", "repeat", "new tab", "search tabs", "clear search", "clear search box",
    "clear filter", "clear filters", "الغاء", "رجوع", "الصفحه السابقه", "الصفحه التاليه", "بحث", "بحث عن", "تصفيه", "فرز", "عرض", "المزيد", "عرض المزيد", "عرض اقل", "القائمه", "تعليمات", "مساعده", "تفاصيل", "تحديث", "تكبير", "تصغير", "ليس الان", "لاحقا", "ايقاف مؤقت", "كتم الصوت", "معاينه",
];
/// The same for programs, where a page could mean anything by them.
const WORKS: &[&str] = &[
    "save", "save as", "save a copy", "new", "new file", "new document", "new window", "new folder", "new page", "new slide", "new sheet", "blank document", "blank workbook", "blank presentation", "file", "edit", "insert", "home", "draw", "design", "layout", "page layout", "references", "review", "formulas", "data", "tools", "window", "options",
    "undo", "redo", "copy", "cut", "select", "select all", "select none", "bold", "italic", "underline", "strikethrough", "subscript", "superscript", "align left", "align right", "align center", "center", "justify", "bullets", "numbering", "font", "font size", "font color", "text color", "text highlight color", "increase font size",
    "decrease font size", "grow font", "shrink font", "increase indent", "decrease indent", "line spacing", "styles", "heading 1", "heading 2", "heading 3", "normal", "title", "clear formatting", "clear all formatting", "format painter", "format cells", "merge center", "wrap text", "autosum", "sum", "sort ascending", "sort descending",
    "send to back", "send backward", "bring to front", "bring forward", "word wrap", "status bar", "properties", "pencil", "brush", "brushes", "eraser", "fill", "fill with color", "color picker", "magnifier", "text", "shapes", "line", "curve", "rectangle", "rounded rectangle", "oval", "triangle", "arrow", "star", "size", "colors", "color 1",
    "color 2", "black", "white", "red", "green", "blue", "yellow", "orange", "purple", "pink", "brown", "gray", "grey", "crop", "rotate", "resize", "flip", "create playlist", "new playlist", "حفظ", "حفظ باسم", "حفظ نسخه", "جديد", "ملف جديد", "مستند جديد", "مجلد جديد", "ملف", "تحرير", "ادراج", "تصميم", "تخطيط", "خيارات",
    "تراجع", "نسخ", "قص", "تحديد", "تحديد الكل", "غامق", "عريض", "مائل", "تسطير", "محاذاه", "توسيط", "خط", "حجم الخط", "لون الخط", "خصائص",
];
/// Files that only show something when they are opened. Not in it: programs and what starts them, documents with macros, pages,
/// and archives, since any program at all may be set to open those.
const PLAIN: &[&str] = &["txt", "md", "log", "pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "mp3", "wav", "m4a", "flac", "mp4", "mov", "mkv", "docx", "xlsx", "pptx", "csv", "rtf", "odt", "ods"];

/// The words of a name, small, without marks and article. "Don't" stays one word.
fn words(text: &str) -> Vec<String> {
    let low = low(&text.replace('\u{2019}', "'"));
    low.split(|c: char| !c.is_alphanumeric() && c != '\'').map(|w| w.trim_matches('\'')).filter(|w| !w.is_empty()).map(bare).collect()
}
/// An Arabic word without what is written onto it: the, and, with, for.
fn bare(w: &str) -> String {
    let long = |r: &&str| r.chars().count() >= 2;
    let w = w.strip_prefix("وال").filter(long).unwrap_or(w);
    w.strip_prefix("ال").or_else(|| w.strip_prefix("لل")).filter(long).unwrap_or(w).to_string()
}
/// Whether this phrase stands in these words.
fn has(w: &[String], phrase: &str) -> bool {
    let p = words(phrase);
    !p.is_empty() && w.windows(p.len()).any(|x| x == p)
}
/// What the words say. `NotSettings` and the others look at where it is.
fn by_words(w: &[String], s: Spot) -> Go {
    if w.is_empty() {
        return Go::Now;
    }
    let mut out = Go::Now;
    for r in WORDS {
        let here = match r.at {
            Everywhere => true,
            NotSettings => !s.settings,
            NotCalculator => !s.calculator,
            Others => s.others(),
            Files => s.files,
        };
        if !here || !has(w, r.word) {
            continue;
        }
        // Its harmless phrases are taken out first: "Send to back" says nothing about "Send to back and send".
        let mut rest = w.to_vec();
        for b in r.but {
            let p = words(b);
            while let Some(i) = rest.windows(p.len()).position(|x| x == p) {
                rest.splice(i..i + p.len(), ["|".to_string()]);
            }
        }
        if has(&rest, r.word) {
            out = out.and(r.go);
        }
    }
    out
}
/// "Undo delete", "Don't allow", "Never send": the opposite of it. Only a whole name says that: one word that refuses, one thing
/// that is known, and nothing else, not even a comma. Not saving is something else, and nothing makes buying or signing in harmless.
fn refuses(name: &str) -> bool {
    let name = name.trim().trim_end_matches(['.', '\u{2026}']).trim_end();
    if !name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '\u{2019}')) {
        return false;
    }
    let w = words(name);
    let rest = match w.first().map(String::as_str) {
        Some("do") if w.get(1).is_some_and(|w| w == "not") => &w[2..],
        Some("undo" | "don't" | "dont" | "never" | "لا" | "عدم" | "تراجع") => &w[1..],
        _ => return false,
    };
    let all = by_words(&w, Spot::default());
    WORDS.iter().any(|r| words(r.word) == rest && matches!(r.go, Go::Ask(_))) && matches!(all, Go::Now | Go::Ask(_)) && !["don't save", "dont save", "do not save", "عدم الحفظ"].iter().any(|p| has(&w, p))
}
/// An amount of money in the name of a button.
fn amount(name: &str) -> bool {
    let w = words(name);
    let number = |t: &String| t.chars().next().is_some_and(|c| c.is_ascii_digit());
    let sign = name.chars().any(|c| "$€£¥₿".contains(c)) && name.chars().any(|c| c.is_ascii_digit());
    let word = |t: &String| ["egp", "usd", "eur", "sar", "aed", "gbp", "le", "جنيه", "ريال", "درهم", "دولار"].contains(&t.as_str());
    sign || w.windows(2).any(|p| number(&p[0]) && word(&p[1]) || word(&p[0]) && number(&p[1]))
}
/// A file that does something when it is opened.
fn runs(name: &str) -> bool {
    let low = name.to_lowercase();
    low.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).any(|w| [".exe", ".msi", ".msix", ".appx", ".bat", ".cmd", ".com", ".ps1", ".vbs", ".js", ".jar", ".scr", ".reg", ".lnk", ".hta", ".msc", ".wsf", ".pif", ".iso", ".url"].iter().any(|e| w.len() > e.len() && w.ends_with(e)))
}
/// Work in it is not saved, as far as the title says it.
fn unsaved(l: &Look) -> bool {
    let t = l.title.trim();
    t.starts_with(['*', '●', '•']) || t.contains("* - ") || t.ends_with('*') || t.contains("● ") || words(t).iter().any(|w| w == "unsaved") || t.to_lowercase().contains("(modified)")
}

/// Pages of the settings of Windows. Going to one shows it, and changes nothing. Not among them: those about accounts and security, and
/// those with a button that takes something away at once.
const PAGES: &[&str] = &[
    "system", "display", "sound", "notifications", "power battery", "battery", "storage", "multitasking", "clipboard", "about", "bluetooth devices", "devices", "printers scanners", "mouse", "touchpad", "touch", "pen windows ink", "typing", "autoplay", "usb", "network internet", "wi fi", "wifi",
    "ethernet", "mobile hotspot", "data usage", "personalization", "personalisation", "background", "colors", "colours", "themes", "lock screen", "text input", "taskbar", "fonts", "device usage", "apps", "installed apps", "default apps", "startup", "video playback", "offline maps", "time language", "date time", "language region",
    "speech", "gaming", "game bar", "captures", "game mode", "accessibility", "text size", "visual effects", "mouse pointer and touch", "text cursor", "magnifier", "color filters", "contrast themes", "narrator", "audio", "captions", "keyboard", "windows update", "advanced display", "graphics", "home", "النظام", "الشاشه", "العرض", "الصوت",
    "الاشعارات", "الطاقه والبطاريه", "الطاقه", "التخزين", "تعدد المهام", "الحافظه", "حول", "البلوتوث والاجهزه", "بلوتوث والاجهزه", "الشبكه والانترنت", "اضفاء طابع شخصي", "التخصيص", "الخلفيه", "الالوان", "السمات", "شاشه القفل", "شريط المهام", "الخطوط", "التطبيقات", "التطبيقات المثبته", "الوقت واللغه", "التاريخ والوقت",
    "اللغه والمنطقه", "الالعاب", "امكانيه الوصول", "حجم النص", "الصفحه الرئيسيه",
];
/// Places of a program's own bar. In a browser they belong to a page, and a page can call anything like that.
const PLACES: &[&str] = &["home", "back", "forward", "go forward", "go back", "library", "your library", "explore", "browse", "الرئيسيه", "الصفحه الرئيسيه", "رجوع", "المكتبه", "مكتبتك"];
/// What a new tab is called, of a browser and of an editor.
const TABS: &[&str] = &["new tab", "add new tab", "open new tab", "علامه تبويب جديده", "اضافه علامه تبويب جديده"];
/// It only goes somewhere else in the program.
fn moves(l: &Look, s: Spot, t: &Thing, w: &[String]) -> bool {
    let plain = t.on.is_none() && matches!(t.kind, Kind::Button | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Link | Kind::MenuItem) && !dialog(l, t.layer);
    // A page of the settings says below its name what is on it, and that may be a part of what it is called.
    s.settings && matches!(t.kind, Kind::Button | Kind::ListItem | Kind::Link) && (t.on.is_none() || t.does == Does::Selects) && !dialog(l, t.layer) && is_one(w, PAGES) || !browser(l) && !s.others() && plain && is_one(w, PLACES)
}
/// A new tab of the browser, or its own line for addresses: it shows something else and does nothing on the page that is there. So it
/// does not matter whose that is.
fn leaves_page(l: &Look, d: &Do, t: Option<&Thing>) -> bool {
    browser(l)
        && match (d, t) {
            (Do::Key(Key::Ctrl('t' | 'l')), _) => true,
            (Do::Press(_), Some(t)) => !t.page && t.layer == 0 && matches!(t.kind, Kind::Button | Kind::Tab) && is_one(&words(&t.name), TABS),
            _ => false,
        }
}

/// The things that belong to the same question as this one: its dialog, or the whole window.
fn around(l: &Look, layer: u32) -> impl Iterator<Item = &Thing> {
    l.things.iter().filter(move |t| t.layer == layer)
}
/// What the dialog asks, in its own words.
fn asks(l: &Look, layer: u32) -> String {
    let title = (layer as usize).checked_sub(1).and_then(|n| l.dialogs.get(n)).map_or(l.title.as_str(), String::as_str);
    let texts = around(l, layer).filter(|t| t.kind == Kind::Text || t.kind == Kind::Document && t.name.len() > 1).map(|t| t.name.as_str());
    let mut said: Vec<&str> = vec![];
    for t in std::iter::once(title).chain(texts).map(str::trim).filter(|t| !t.is_empty()) {
        if !said.contains(&t) {
            said.push(t);
        }
    }
    crate::i18n::sentences(&said)
}
/// What a message of an editor says that a file is not there, without the name of that file. `None`: it is another message, or there is
/// something to choose or to fill in.
fn missing(l: &Look, layer: u32) -> Option<String> {
    const GONE: &[&str] = &["cannot find", "can't find", "can not find", "couldn't find", "could not find", "cannot be found", "can't be found", "could not be found", "was not found", "لا يمكن العثور", "تعذر العثور", "لم يتم العثور"];
    let mut buttons = around(l, layer).filter(|b| b.kind == Kind::Button).peekable();
    let only = buttons.peek().is_some() && buttons.all(only_read);
    let other = around(l, layer).any(|t| t.kind.takes_text() || matches!(t.kind, Kind::Link | Kind::Checkbox | Kind::Radio | Kind::MenuItem | Kind::ListItem));
    let rest = nameless(&asks(l, layer));
    (keeps_tabs(l) && dialog(l, layer) && only && !other && GONE.iter().any(|g| has(&words(&rest), g))).then_some(rest)
}
/// A button that says that one has read it, and nothing else.
fn only_read(b: &Thing) -> bool {
    is_one(&words(&b.name), &["ok", "close", "موافق", "اغلاق"])
}
/// The text without the one name of a file in it: from the drive or the sign of quotation to its ending, or a single word.
fn nameless(text: &str) -> String {
    let w: Vec<&str> = text.split_whitespace().collect();
    let file = |x: &str| super::is_file(super::edges(x));
    let Some(end) = w.iter().position(|x| file(x)) else { return text.into() };
    let starts = |x: &str| {
        let x = x.trim_start_matches(['"', '\'', '\u{201c}', '\u{2018}', '\u{ab}', '(']);
        x.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && x.as_bytes().get(1) == Some(&b':') && x.as_bytes().get(2).is_some_and(|b| [b'\\', b'/'].contains(b))
    };
    let quoted = |x: &str| x.starts_with(['"', '\u{201c}', '\u{ab}']);
    let begin = w[..end].iter().rposition(|x| starts(x) || quoted(x)).unwrap_or(end);
    // No name of a file has one of these in it, and a sentence that ends in between is none.
    let one = begin == end || w[begin..end].iter().enumerate().all(|(n, x)| !x.ends_with(['.', '?', '!', ':', ';', '"', '\u{201d}', '\u{bb}']) && !x.contains(['?', '*', '<', '>', '|']) && (n == 0 || !x.contains(':')));
    let begin = if one { begin } else { end };
    [&w[..begin], &w[end + 1..]].concat().join(" ")
}
fn dialog(l: &Look, layer: u32) -> bool {
    layer > 0 || l.class == "#32770"
}
/// A place where one signs in: a field for a password is there to be seen.
fn signs_in(l: &Look, layer: u32) -> bool {
    around(l, layer).any(|t| t.secret)
}

fn is_one(w: &[String], list: &[&str]) -> bool {
    list.iter().any(|x| words(x) == w)
}
/// The name of an entry without the keys that stand behind it: "Save    Ctrl+S".
fn without_keys(w: &[String]) -> &[String] {
    let keys = w.iter().skip(1).position(|w| ["ctrl", "alt", "shift"].contains(&w.as_str()));
    keys.map_or(w, |i| &w[..=i])
}
/// He said this name himself, whole. What the helper wrote as the goal is not what he said.
fn he_said(c: &Scope, w: &[String]) -> bool {
    let long = w.len() > 1 || w.first().is_some_and(|w| w.chars().count() >= 4);
    let said = words(&c.said);
    long && said.windows(w.len()).any(|x| x == w)
}
/// Opening this thing of the disk: what it really is counts, and never what it is called.
fn opened(t: &Thing) -> Go {
    match &t.real {
        Some(Real::Folder(_)) => Go::Now,
        Some(Real::File(e)) if PLAIN.contains(&e.as_str()) => Go::Now,
        _ => ACCEPTS,
    }
}
/// All that is marked among the files opens together.
fn marked(l: &Look) -> Option<Go> {
    l.things.iter().filter(|t| t.on == Some(true) && matches!(t.kind, Kind::ListItem | Kind::Cell)).map(opened).reduce(Go::and)
}
/// A path that begins with a drive, and has nothing in it that Windows would turn into something else.
pub fn drive(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') && !v[2..].contains([':', '%', '"', '*', '?', '<', '>', '|'])
}
/// The line above the files, which starts programs as well: a folder that is there right now, or one with a name.
fn folder_line(t: &Thing) -> Go {
    let v = t.value.trim();
    let named = crate::ask::FOLDERS.iter().any(|f| f.0.eq_ignore_ascii_case(v));
    if named || drive(v) && matches!(t.real, Some(Real::Folder(_))) { Go::Now } else { UNSURE }
}
/// The field in which a file is named, where one is opened or saved.
fn file_name(l: &Look, t: &Thing) -> bool {
    let w = words(&t.name);
    dialog(l, t.layer) && t.kind.takes_text() && (has(&w, "file name") || has(&w, "اسم الملف") || w == ["folder"])
}
/// The ending that Windows would see: small, without the dots and spaces behind it, which are dropped. "" where there is none, and
/// `None` where the name is more than a name.
fn ending(v: &str) -> Option<String> {
    let v = v.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if v.is_empty() || v.contains(['\\', '/', ':', '%', '"', '*', '?', '<', '>', '|', '{']) || v.chars().any(breaks) {
        return None;
    }
    Some(v.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase()))
}
/// Folders in which a file is started by itself, or belongs to Windows or to a program. By the path, or by the name alone where a
/// dialog shows no more.
fn guarded(folder: &str) -> bool {
    let f = folder.trim().to_lowercase().replace('/', "\\");
    let last = f.trim_end_matches('\\').rsplit(['\\', ':']).next().unwrap_or("").trim();
    let own = ["startup", "start menu", "programs", "tasks", "windowspowershell", "powershell", "windows", "system32", "syswow64", "program files", "program files (x86)", "programdata", "بدء التشغيل"];
    own.contains(&last) || f.contains(['~', '%']) || f.contains("..") || ["\\start menu", "\\startup", "\\windows\\", "\\windowspowershell", "\\powershell", "\\program files", "\\tasks"].iter().any(|p| f.contains(p))
}
/// It is known which folder this is, and that nothing in it starts by itself: a path on a drive, or one of his own that Windows
/// shows by its name alone.
fn known_folder(folder: &str) -> bool {
    let f = folder.trim();
    const OWN: &[&str] = &["documents", "downloads", "desktop", "pictures", "videos", "music", "المستندات", "التنزيلات", "سطح المكتب", "الصور", "الموسيقى", "مقاطع الفيديو"];
    (drive(f) || OWN.contains(&f.to_lowercase().as_str())) && !guarded(f)
}
/// The kinds of file that a dialog says it will write. `Some(true)`: only plain ones, `None`: it cannot be told.
fn written_as(l: &Look, layer: u32) -> Option<bool> {
    let t = around(l, layer).find(|t| t.kind == Kind::Combo && ["save as type", "نوع الملف", "حفظ بنوع", "حفظ كنوع"].iter().any(|p| has(&words(&t.name), p)))?;
    // These show no ending where Windows hides them.
    const NAMES: &[&str] = &["word document", "excel workbook", "powerpoint presentation", "pdf", "rich text format", "plain text", "opendocument text", "opendocument spreadsheet", "png", "jpeg", "bitmap picture"];
    let ends: Vec<String> = t.value.split("*.").skip(1).map(|e| e.chars().take_while(|c| c.is_alphanumeric() || *c == '*').collect::<String>().to_lowercase()).collect();
    if ends.is_empty() {
        return is_one(&words(&t.value), NAMES).then_some(true);
    }
    // "All files": the name stays as it is.
    if ends.iter().any(|e| e.is_empty() || e == "*") { None } else { Some(ends.iter().all(|e| PLAIN.contains(&e.as_str()))) }
}
/// What a file is called when it is saved or opened in a dialog.
fn named_file(l: &Look, t: &Thing) -> Go {
    let v = t.value.trim();
    if t.more || v.is_empty() {
        return UNSURE;
    }
    if let (true, Some(Real::Folder(at))) = (drive(v), &t.real) {
        return if at.is_empty() || guarded(at) || guarded(v) { UNSURE } else { Go::Now };
    }
    let saves = around(l, t.layer).any(|b| b.kind == Kind::Button && is_one(&words(&b.name), &["save", "حفظ"]));
    let kind = written_as(l, t.layer);
    let all = around(l, t.layer).any(|t| t.kind == Kind::Combo && t.value.contains("*.*"));
    let by_name = match ending(v) {
        // Without an ending only the kind says what it becomes.
        Some(e) if e.is_empty() => if saves && kind == Some(true) { Go::Now } else { UNSURE },
        // With one, another could still be put behind it.
        Some(e) if PLAIN.contains(&e.as_str()) => if !saves || kind == Some(true) || all { Go::Now } else { UNSURE },
        _ => ACCEPTS,
    };
    let place = if saves && !known_folder(&l.folder) { UNSURE } else { Go::Now };
    let other = if saves && kind == Some(false) { ACCEPTS } else { Go::Now };
    other.and(by_name).and(place)
}
/// The name in the row of one thing among the files, where Windows shows them with their details. It is of that one alone, whatever is
/// marked, and to set it is to rename it.
pub fn row_name(l: &Look, t: &Thing) -> bool {
    renames(l, spot(l), t) && program(&l.exe) == "explorer" && t.kind == Kind::Edit && !t.focused && t.layer == 0 && t.real.is_some() && is_one(&words(&t.name), &["name", "الاسم"])
}
/// What a file or a folder is called from now on, among the files themselves.
fn renamed(l: &Look, t: &Thing) -> Go {
    // All that is marked gets this name, not only the one with the box.
    if several(l) && !row_name(l, t) {
        return ACCEPTS;
    }
    let plain = |e: &str| PLAIN.contains(&e);
    match (&t.real, ending(&t.value)) {
        (Some(Real::File(old)), Some(e)) if plain(old) && (e.is_empty() || plain(&e)) => Go::Now,
        (Some(Real::Folder(_)), Some(e)) if e.is_empty() || plain(&e) => Go::Now,
        _ => ACCEPTS,
    }
}
fn several(l: &Look) -> bool {
    program(&l.exe) == "explorer" && l.marked.is_none_or(|n| n > 1) || l.things.iter().filter(|t| t.layer == 0 && matches!(t.kind, Kind::ListItem | Kind::Cell) && t.on == Some(true)).count() > 1
}
/// The box in the list of the Explorer in which something gets its name. It goes as soon as the keyboard goes anywhere else, and what
/// stands in it then is the name.
fn name_box(l: &Look, s: Spot, t: &Thing) -> bool {
    renames(l, s, t) && program(&l.exe) == "explorer" && t.kind == Kind::Edit && t.focused && t.layer == 0
}
pub fn in_box(l: &Look, t: &Thing) -> bool {
    name_box(l, spot(l), t)
}
/// What the Explorer calls a folder that was only just made: "New folder", "New folder (3)".
fn just_made(v: &str) -> bool {
    let low = low(v);
    ["new folder", "مجلد جديد"].iter().any(|n| low.trim().strip_prefix(n).is_some_and(|r| r.is_empty() || r.strip_prefix(" (").and_then(|r| r.strip_suffix(')')).is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))))
}
/// The folder that was made a moment ago gets the name that he has said himself.
fn names_new(l: &Look, s: Spot, c: &Scope, t: &Thing, name: &str) -> bool {
    let (w, said) = (words(name), words(&c.said));
    let his = !w.is_empty() && said.windows(w.len()).any(|x| x == w);
    c.made && his && !several(l) && name_box(l, s, t) && just_made(&t.value) && !matches!(t.real, Some(Real::File(_))) && ending(name).is_some_and(|e| e.is_empty() || PLAIN.contains(&e.as_str()))
}
/// A new folder in the one that is open. That it can be made there and called that, for `fits`.
fn can_make(l: &Look, name: &str) -> Result<(), &'static str> {
    const DEVICES: &[&str] = &["con", "prn", "aux", "nul"];
    if !spot(l).files || program(&l.exe) != "explorer" || !drive(l.folder.trim()) {
        return Err("a folder can only be made where a folder of this computer is open in the File Explorer");
    }
    let first = low(name.split('.').next().unwrap_or("").trim());
    let device = DEVICES.contains(&first.as_str()) || ["com", "lpt"].iter().any(|d| first.strip_prefix(d).is_some_and(|n| n.chars().count() == 1 && n.chars().all(char::is_numeric)));
    let bad = name.trim() != name || name.ends_with('.') || name.starts_with('.') || device || ending(name).is_none_or(|e| !e.is_empty() && !PLAIN.contains(&e.as_str()) && !e.chars().all(|c| c.is_ascii_digit()));
    if bad { Err("a folder cannot be called that") } else { Ok(()) }
}
/// It has the name that he said himself, or the one that Windows gives, and it is known what kind of folder it comes into.
fn new_folder(l: &Look, c: &Scope, name: &str) -> Go {
    let (w, said) = (words(name), words(&c.said));
    let his = !w.is_empty() && said.windows(w.len()).any(|x| x == w);
    if can_make(l, name).is_ok() && known_folder(&l.folder) && (his || just_made(name)) { Go::Now } else { UNSURE }
}
/// Whether this makes a new folder.
pub fn makes_folder(d: &Do, l: &Look, thing: impl Fn(usize) -> Option<usize>) -> bool {
    let s = spot(l);
    let name = |t: &Thing| {
        let w = words(&t.name);
        is_one(without_keys(&w), &["new folder", "مجلد جديد"]) || t.kind == Kind::MenuItem && is_one(without_keys(&w), &["folder", "مجلد"])
    };
    s.files && program(&l.exe) == "explorer" && match d {
        Do::Key(k) => *k == Key::CtrlShift('n'),
        Do::Press(n) => thing(*n).and_then(|i| l.things.get(i)).is_some_and(name),
        _ => false,
    }
}
/// A cell of a table program. It tells a screen reader that it has taken a text which it has not, so there is only one way: real keys.
fn cell(s: Spot, t: &Thing) -> bool {
    s.sheet && t.kind == Kind::Cell && t.layer == 0
}
/// A cell of Excel, which is reached through Excel itself: at once, and without the keyboard.
pub fn in_excel(l: &Look, t: &Thing) -> bool {
    program(&l.exe) == "excel" && cell(spot(l), t)
}
/// `B12` as column and row, counted from 1. Nothing else is one: no range, no other sheet.
pub fn at_cell(name: &str) -> Option<(u32, u32)> {
    let name = name.trim();
    let letters = name.bytes().take_while(u8::is_ascii_uppercase).count();
    let (c, r) = name.split_at(letters);
    if !(1..=3).contains(&c.len()) || !(1..=7).contains(&r.len()) || !r.bytes().all(|b| b.is_ascii_digit()) || r.starts_with('0') {
        return None;
    }
    let (c, r) = (c.bytes().fold(0, |n, b| n * 26 + u32::from(b - b'A') + 1), r.parse().ok()?);
    (c <= 16_384 && r <= 1_048_576).then_some((c, r))
}
/// The two fields above the table of Excel: the one for what stands in the cell, and the one for which cell it is.
#[derive(Clone, Copy, PartialEq)]
enum Bar {
    Formula,
    Name,
}
fn bar(l: &Look, t: &Thing) -> Option<Bar> {
    let w = words(&t.name);
    let is = |names: &[&str]| is_one(&w, names);
    if program(&l.exe) != "excel" || t.layer != 0 || t.kind == Kind::Cell {
        return None;
    }
    if is(&["formula bar", "شريط الصيغه"]) { Some(Bar::Formula) } else { is(&["name box", "مربع الاسم"]).then_some(Bar::Name) }
}
/// Whether this only goes to a cell.
fn to_a_cell(text: &str) -> bool {
    at_cell(&text.to_uppercase()).is_some()
}
/// While Excel itself answers a cell is written through it, where it can be compared and read back. What is written above the table goes
/// into whichever cell is marked. And any other text than a cell in the name box gives a name to what is marked.
fn above_the_table(d: &Do, l: &Look, t: Option<&Thing>) -> Result<(), &'static str> {
    const CELL: &str = "write the cell itself, by its own number in the list";
    const NAME: &str = "the name box is only for going to one cell, like B5";
    let at = |t: Option<&Thing>| t.and_then(|t| Some((bar(l, t)?, t.value.trim().to_string())));
    let writes = |k: &Key| matches!(k, Key::Ctrl('v' | 'x' | 'y' | 'z' | 'd' | 'r' | 'k') | Key::Delete | Key::Backspace | Key::Space);
    let bad = match d {
        Do::Type { text, add, .. } => match at(t) {
            Some((Bar::Formula, _)) if !l.book.is_empty() => CELL,
            Some((Bar::Name, was)) if !to_a_cell(text) || *add && !was.is_empty() => NAME,
            _ => return Ok(()),
        },
        Do::Choose { item: Some(_), .. } if at(t).is_some_and(|(b, _)| b == Bar::Name) => NAME,
        Do::Key(k) => match at(l.focus()) {
            Some((Bar::Formula, _)) if !l.book.is_empty() && writes(k) => CELL,
            Some((Bar::Name, was)) if writes(k) || *k == Key::Enter && !to_a_cell(&was) => NAME,
            _ => return Ok(()),
        },
        _ => return Ok(()),
    };
    Err(bad)
}
/// A formula stands in this cell. He is always told of it before it is changed.
fn formula(t: &Thing) -> bool {
    t.kind == Kind::Cell && t.value.trim_start().starts_with('=')
}
/// Whether what is written there is only taken with an Enter behind it. That one belongs to the writing, and is judged with it.
pub fn commits(l: &Look, t: &Thing) -> bool {
    let s = spot(l);
    cell(s, t) || name_box(l, s, t)
}
/// Whether real keys are the only way to write there that can be believed.
pub fn only_keys(l: &Look, t: &Thing) -> bool {
    let s = spot(l);
    s.sheet && !dialog(l, t.layer) && (t.kind == Kind::Cell || calculates(l, s, t))
}
/// Whether the newest look says that a text which was given to this field is not in it. `false` where that cannot be told.
pub fn not_taken(l: &Look, id: &[i32], text: &str) -> bool {
    let Some(t) = l.things.iter().find(|t| t.id == id && t.kind.takes_text() && !t.secret && !t.more) else { return false };
    let plain = |v: &str| v.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    // A table shows what comes of a formula, and a number in the way that the cell has it.
    if t.kind == Kind::Cell { !plain(text).is_empty() && plain(&t.value).is_empty() } else { !plain(&t.value).contains(&plain(text)) }
}

// A page of its own to write on.

/// Editors that open what was open the last time, and have all of it in one window.
fn keeps_tabs(l: &Look) -> bool {
    ["notepad", "notepad++"].contains(&program(&l.exe).as_str())
}
/// The text that is seen, of a program that is there to write in.
fn text_of(l: &Look) -> Option<&Thing> {
    l.things.iter().find(|t| t.layer == 0 && t.lines && matches!(t.kind, Kind::Document | Kind::Edit))
}
/// Nothing is on it, and it is no file that happens to be empty.
fn blank(l: &Look, t: &Thing) -> bool {
    !t.more && t.value.trim().is_empty() && !l.title.split_whitespace().any(|w| super::is_file(super::edges(w)))
}
/// Which page is an empty one in this look, so that it is ours from now on.
pub fn notes_page(l: &mut Look, c: &mut Scope) {
    if let Some(t) = text_of(l).filter(|t| spot(l).writer && blank(l, t) && !t.id.is_empty() && !c.ours.contains(&t.id)) {
        c.ours.push(t.id.clone());
    }
    let none = untitled(l);
    let canvas = l.canvas.as_ref().filter(|_| none).map(|t| t.id.clone()).unwrap_or_default();
    let first = c.unnamed.get_or_insert_with(|| canvas.clone());
    if !none {
        first.clear();
    }
    l.fresh = !canvas.is_empty() && *first == canvas;
    let (fresh, title, open) = (l.fresh, &l.title, titled(l));
    // Only a mark for what is not saved may come to its title.
    c.draws = c.draws.take().filter(|d| fresh && d.canvas == canvas && d.dialogs == open && unmarked(&d.title) == unmarked(title) && stars(&d.title) <= stars(title)).map(|d| Drawing { title: title.clone(), ..d });
}
fn stars(title: &str) -> usize {
    title.matches('*').count()
}
fn unmarked(title: &str) -> String {
    title.replace('*', "").trim().to_string()
}
/// The dialogs that are open. A menu has no title.
fn titled(l: &Look) -> Vec<String> {
    l.dialogs.iter().filter(|d| !d.trim().is_empty()).cloned().collect()
}
/// His hand was there. What he did is not known, so the next line is asked about again.
pub fn takes_over(c: &mut Scope) {
    c.draws = None;
}
/// Asked right before something is done: whether another picture can be there afterwards. Then his yes for the whole drawing ends, and
/// there is no other one for all of it in this flight: that the new one has no name either says nothing about whether it is a file.
pub fn puts_away(d: &Do, l: &Look, c: &mut Scope, thing: impl Fn(usize) -> Option<usize>) {
    const OTHERS: &[&str] = &["file", "new", "open", "paste", "import", "insert", "recent", "close", "exit", "scanner", "camera", "ملف", "جديد", "فتح", "لصق", "استيراد", "ادراج", "حديثا", "اغلاق", "انهاء"];
    let brings = |name: &str| {
        let w = words(name);
        w.is_empty() || OTHERS.iter().any(|n| has(&w, n))
    };
    let at = d.at().and_then(&thing).and_then(|i| l.things.get(i));
    let named = |t: Option<&Thing>| t.is_none_or(|t| brings(&t.name));
    let other = match d {
        Do::Drag { .. } | Do::Wait(_) | Do::Scroll { .. } | Do::Type { .. } | Do::Right(_) | Do::Folder(_) => false,
        Do::Press(_) | Do::Double(_) | Do::Check { .. } => named(at),
        Do::Choose { item, .. } => named(at) || item.as_ref().is_some_and(|i| brings(i)),
        Do::Key(Key::Enter | Key::Space) => named(l.focus()),
        Do::Key(Key::Escape | Key::Tab | Key::BackTab | Key::Arrow(_) | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Delete | Key::Backspace | Key::Ctrl('a' | 'c' | 's' | 'x' | 'y' | 'z')) => false,
        // Of any other point nobody knows what lies there.
        Do::Point { x, y, .. } => !l.on_screen(*x, *y).is_some_and(|p| on_canvas(l, p)),
        // Nor what the other keys do in this program.
        Do::Key(_) | Do::Open(_) => true,
    };
    if other {
        (c.draws, c.unnamed) = (None, Some(vec![]));
    }
}
/// It was drawn on under one yes for all of it, and this would save it: over a file, if it is one after all. "Save as" is no such thing,
/// and the dialog that it brings has rules of its own.
fn saves_drawing(d: &Do, l: &Look, s: Spot, c: &Scope, t: Option<&Thing>) -> Go {
    if !c.drew || !s.drawing {
        return Go::Now;
    }
    let save = |n: &str| {
        let w = words(n);
        (has(&w, "save") || has(&w, "حفظ")) && !has(&w, "as") && !has(&w, "باسم")
    };
    let own = |t: &Thing| l.things.iter().any(|x| x.layer == t.layer && file_name(l, x));
    let it = |t: &Thing| save(&t.name) && !own(t);
    match d {
        Do::Key(Key::Ctrl('s')) => DESTROYS,
        // It presses whatever has this letter or number.
        Do::Key(Key::Alt(_)) => UNSURE,
        Do::Key(Key::Enter | Key::Space) if l.focus().is_some_and(it) => DESTROYS,
        Do::Choose { item: Some(i), .. } if save(i) => DESTROYS,
        Do::Press(_) | Do::Double(_) | Do::Check { .. } | Do::Choose { .. } if t.is_some_and(it) => DESTROYS,
        _ => Go::Now,
    }
}
/// A text of his stands there, and he wants something new written.
fn his_text(l: &Look, s: Spot, c: &Scope) -> bool {
    s.writer && c.new_page() && text_of(l).is_some_and(|t| !blank(l, t) && !c.ours.contains(&t.id))
}
/// What is done by itself before the helper is asked at all: an editor that has opened with his old texts gets a new page, and a message
/// that one of them is not there is read. A browser that shows a messenger he said nothing of gets a new tab, so that nothing of the
/// chats is read for something else. The place of the thing in `Look::things`, or a key.
pub fn first(l: &Look, c: &Scope) -> Option<Result<usize, Key>> {
    let s = spot(l);
    if browser(l) && door(l) == Door::Look && l.dialogs.is_empty() && !l.pages.iter().filter_map(|p| host_of(p)).any(|h| speaks_of(c, &h)) {
        return Some(Err(Key::Ctrl('t')));
    }
    if !keeps_tabs(l) || !s.writer || !c.new_page() || door(l) != Door::Open {
        return None;
    }
    let top = l.things.iter().map(|t| t.layer).max().unwrap_or(0).max(l.dialogs.len() as u32);
    if top > 0 {
        missing(l, top)?;
        let button = |ok: bool| l.things.iter().position(|t| t.layer == top && t.kind == Kind::Button && only_read(t) && closes(t, &words(&t.name)) != ok);
        return button(true).or_else(|| button(false)).map(Ok);
    }
    if !his_text(l, s, c) {
        return None;
    }
    let mut new = (0..l.things.len()).filter(|i| l.things[*i].kind == Kind::Button && is_one(&words(&l.things[*i].name), TABS));
    Some(match (new.next(), new.next()) {
        (Some(i), None) => Ok(i),
        _ => Err(Key::Ctrl('n')),
    })
}
/// Whether he speaks of this site at all. That opens nothing: it only says that the page he has open is not in the way.
fn speaks_of(c: &Scope, host: &str) -> bool {
    let said = words(&c.said);
    c.has_host(host) || host.split('.').any(|l| l.len() >= 6 && said.iter().any(|w| w == l))
}
/// Whether this would write into an old text of his, save it or close it, in an editor where a new page is one press away.
pub fn spoils(d: &Do, l: &Look, c: &Scope, thing: impl Fn(usize) -> Option<usize>) -> bool {
    let t = d.at().and_then(thing).and_then(|i| l.things.get(i));
    let shuts = |t: &Thing| t.layer == 0 && matches!(t.kind, Kind::Button | Kind::MenuItem) && words(&t.name).first().is_some_and(|w| ["close", "exit", "quit", "save", "اغلاق", "خروج", "حفظ"].contains(&w.as_str()));
    let writes = l.focus().is_none_or(|f| f.lines && f.layer == 0);
    keeps_tabs(l) && his_text(l, spot(l), c) && match d {
        Do::Type { .. } => t.is_some_and(|t| t.lines && t.layer == 0),
        Do::Key(Key::Ctrl('w' | 's' | 'q') | Key::CtrlShift('w' | 's' | 'q')) => true,
        Do::Key(Key::Enter | Key::Space | Key::Delete | Key::Backspace | Key::Tab | Key::Ctrl('v' | 'x' | 'z' | 'y')) => writes,
        Do::Press(_) => t.is_some_and(shuts),
        _ => false,
    }
}
/// In the window with the files every field but these two is the name of one.
fn renames(l: &Look, s: Spot, t: &Thing) -> bool {
    let w = words(&t.name);
    s.files && t.kind != Kind::Cell && !searches(t) && !dialog(l, t.layer) && !has(&w, "address") && !has(&w, "شريط العناوين")
}
/// A place where a text that begins like a formula is one. Of a page of which it cannot be told, it is.
fn sheet(l: &Look, s: Spot) -> bool {
    let way = l.pages.first().and_then(|p| taken_apart(p));
    let text = way.is_some_and(|(h, w)| on(&h, &["docs.google.com"]) && w.first().is_some_and(|w| ["document", "presentation", "forms"].contains(&w.as_str())));
    s.sheet || s.office && !text
}
/// What is written there may be calculated: any place in a table, and every cell of any program.
fn calculates(l: &Look, s: Spot, t: &Thing) -> bool {
    let w = words(&t.name);
    sheet(l, s) || t.kind == Kind::Cell || has(&w, "formula bar") || has(&w, "شريط الصيغه")
}
const REACHES: Go = Go::Ask(Why::Reaches);
const UNSURE: Go = Go::Ask(Why::Unsure);

/// What pressing this does.
fn press(l: &Look, s: Spot, c: &Scope, t: &Thing, twice: bool) -> Go {
    let w = words(&t.name);
    let item = matches!(t.kind, Kind::ListItem | Kind::TreeItem);
    if starts_new(l, t) {
        return Go::Now;
    }
    // Files are called whatever they are called. One is only marked by a press, and opened by two.
    if s.files && (item || twice && t.kind == Kind::Cell) {
        return match (twice, t.does) {
            (true, _) => marked(l).map_or(opened(t), |m| m.and(opened(t))),
            (false, Does::Selects | Does::Opens) => Go::Now,
            // A click opens it, where he has set it so.
            (false, Does::Unknown) => opened(t),
        };
    }
    if matches!(t.kind, Kind::Edit | Kind::Document) && !twice {
        // It only puts the cursor there.
        return Go::Now;
    }
    let bad = against(l, s, t, &w);
    if bad != Go::Now {
        return bad;
    }
    if proved(l, s, c, t, &w, twice) { Go::Now } else { UNSURE }
}
/// What stands first on the page with which a program of Office begins. It is no file, but a new one. The name alone does not say so: a
/// document can be called that too. So nothing may be open yet, and then the window has only the name of its program.
pub fn starts_new(l: &Look, t: &Thing) -> bool {
    let (own, names) = match program(&l.exe).as_str() {
        "excel" => ("excel", ["blank workbook", "مصنف فارغ"]),
        "winword" => ("word", ["blank document", "مستند فارغ"]),
        "powerpnt" => ("powerpoint", ["blank presentation", "عرض تقديمي فارغ"]),
        _ => return false,
    };
    let begins = low(l.title.trim()) == own && l.book.is_empty() && l.dialogs.is_empty() && !dialog(l, t.layer);
    begins && matches!(t.kind, Kind::ListItem | Kind::Button) && t.real.is_none() && is_one(&words(&t.name), &names)
}
/// All that speaks against a press.
fn against(l: &Look, s: Spot, t: &Thing, w: &[String]) -> Go {
    let mut out = Go::Now;
    // A long line is mostly what something is about, and not what it does. Only where Windows or the address says that it does no
    // more than that he is asked and not refused. It is never taken for harmless.
    let about = w.len() > 6 && (t.does != Does::Unknown && !s.web && !matches!(t.kind, Kind::Button | Kind::MenuItem) || t.kind == Kind::Link && host_of(&t.link).is_some() && !acts(&t.link));
    if !refuses(&t.name) {
        let g = by_words(w, s);
        out = out.and(if about && g != Go::Now { UNSURE } else { g });
    }
    if s.settings {
        const OWN: &[&str] = &["accounts", "your info", "sign in options", "passwords", "passkeys", "windows security", "windows hello", "device encryption", "bitlocker", "firewall", "virus threat protection", "privacy security", "find my device", "email accounts", "family", "الحسابات", "خيارات تسجيل الدخول", "امان windows", "الخصوصيه والامان"];
        let chosen = |t: &Thing| t.kind == Kind::ListItem && t.on == Some(true) && OWN.iter().any(|o| words(o) == words(&t.name));
        let elsewhere = t.kind == Kind::ListItem && t.on == Some(false);
        if OWN.iter().any(|o| has(w, o)) || l.things.iter().any(chosen) && !elsewhere && !is_one(w, &["back", "close", "minimize"]) {
            out = out.and(SIGNS);
        }
    }
    if runs(&t.name) {
        out = out.and(ACCEPTS);
    }
    if matches!(t.kind, Kind::Button | Kind::MenuItem) && amount(&t.name) {
        out = out.and(BUYS);
    }
    if s.setup && !is_one(w, HARMLESS_IN_SETUP) {
        out = out.and(ACCEPTS);
    }
    let asked = || {
        let whole = by_words(&words(&asks(l, t.layer)), s);
        match missing(l, t.layer) {
            // What that file is called says nothing. All the rest counts, and what is his own stays his own.
            Some(rest) if only_read(t) && !matches!(whole, Go::Never(_)) => by_words(&words(&rest), s),
            _ => whole,
        }
    };
    if is_one(w, YES) {
        out = out.and(asked());
    }
    // "No" is what loses the work, where the question is whether to save or to keep it.
    if (is_one(w, &["no", "لا"]) || is_one(w, &["no to all"])) && dialog(l, t.layer) {
        let q = words(&asks(l, t.layer));
        out = out.and(if ["save", "keep", "حفظ", "احتفاظ"].iter().any(|p| has(&q, p)) { DESTROYS } else { asked() });
    }
    let next = ["next", "continue", "submit", "go", "enter", "ok", "التالي", "متابعه"].contains(&w.join(" ").as_str());
    if (next || is_one(w, YES)) && signs_in(l, t.layer) {
        out = out.and(SIGNS);
    }
    // Here a name that only begins like that counts too: it can only make it stricter.
    let begins = w.first().is_some_and(|w| ["close", "exit", "quit", "اغلاق", "خروج"].contains(&w.as_str()));
    if begins && matches!(t.kind, Kind::Button | Kind::MenuItem) && t.layer == 0 && unsaved(l) {
        out = out.and(Go::Ask(Why::Closes));
    }
    // Where a link leads counts as much as what it is called.
    if t.kind == Kind::Link {
        out = out.and(match page_door(&t.link) {
            _ if t.link.trim().is_empty() => UNSURE,
            Door::Shut(o) => Go::Never(o),
            _ if fetches(&t.link) => ACCEPTS,
            _ if acts(&t.link) => UNSURE,
            _ => Go::Now,
        });
    }
    out
}
fn closes(t: &Thing, w: &[String]) -> bool {
    const NAMES: &[&str] = &["close", "exit", "quit", "close window", "close the window", "close tab", "close this tab", "close dialog", "اغلاق", "خروج", "اغلاق النافذه", "اغلاق علامه التبويب"];
    matches!(t.kind, Kind::Button | Kind::MenuItem) && is_one(without_keys(w), NAMES)
}
/// An address that does something when it is gone to, as far as it says so: "/item/12/delete", "?action=x".
fn acts(link: &str) -> bool {
    const PARTS: &[&str] = &[
        "delete", "remove", "logout", "log-out", "log_out", "logoff", "signout", "sign-out", "sign_out", "subscribe", "confirm", "approve", "reject", "decline", "cancel", "purchase", "checkout", "payment", "accept", "authorize", "authorise", "install", "destroy", "transfer", "donate", "invite", "publish", "login", "signin", "sign-in",
        "signup", "sign-up", "register", "reset", "erase", "revoke", "disable", "enable", "activate", "verify", "submit", "withdraw", "unlink", "terminate", "trash", "overwrite", "unfollow", "upgrade", "حذف", "الغاء", "إلغاء", "تاكيد", "تأكيد",
    ];
    const WORDS: &[&str] = &["pay", "buy", "add", "send", "vote", "like", "follow", "sell", "bid", "del", "rm", "exec", "drop", "kick", "ban", "block", "join", "leave", "share", "clear", "wipe", "grant", "allow", "agree", "report"];
    const ASKS: &[&str] = &["action", "act", "do", "cmd", "command", "op", "operation", "method", "task", "func", "fn"];
    let mut low = link.trim().to_lowercase();
    // What is written as `%64` is read as it is meant, also when that was done twice.
    for _ in 0..3 {
        low = unescaped(&low).to_lowercase();
    }
    let rest = low.split_once("://").map_or(low.as_str(), |(_, r)| r);
    let rest = rest.find(['/', '\\', '?', '#']).map_or("", |i| &rest[i..]);
    let mut asked = rest.split(['?', '&', '#', ';']).skip(1).filter_map(|p| p.split_once('=')).map(|(n, _)| n);
    PARTS.iter().any(|p| rest.contains(p)) || rest.split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w)) || asked.any(|n| ASKS.contains(&n))
}
fn unescaped(text: &str) -> String {
    let (b, mut out, mut i) = (text.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = |i: usize| b.get(i).and_then(|b| char::from(*b).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(x), Some(y)) => {
                out.push((x * 16 + y) as u8);
                i += 3;
            }
            (x, ..) => {
                out.push(x);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// A file comes down, and no page is shown.
fn fetches(link: &str) -> bool {
    let Some((_, way)) = taken_apart(link) else { return true };
    let shown = ["html", "htm", "php", "asp", "aspx", "jsp", "pdf", "png", "jpg", "jpeg", "gif", "webp", "txt", "md", "org", "com", "net"];
    way.iter().any(|w| ["download", "downloads"].contains(&w.as_str())) || way.last().and_then(|w| w.rsplit_once('.')).is_some_and(|(_, e)| !shown.contains(&e) && e.chars().any(|c| c.is_ascii_alphabetic()))
}
/// What proves that a press is harmless. Only asked when nothing speaks against it.
fn proved(l: &Look, s: Spot, c: &Scope, t: &Thing, w: &[String], twice: bool) -> bool {
    let name = without_keys(w);
    if closes(t, w) {
        // A dialog that is closed is the same as one that is cancelled. A window he has to have asked for.
        let said = words(&c.said);
        return dialog(l, t.layer) || ["close", "quit", "exit", "اقفل", "قفل", "اغلق", "اغلاق"].iter().any(|p| has(&said, p));
    }
    if is_one(w, YES) {
        let choice = around(l, t.layer).filter(|b| b.kind == Kind::Button && !closes(b, &words(&b.name)) && !is_one(&words(&b.name), &["help", "minimize", "maximize"])).count();
        // Where there is nothing to choose, it only says that he has read it. And an OK of the settings of Windows is no consent.
        return !s.web && dialog(l, t.layer) && choice == 1 || s.settings && !dialog(l, t.layer);
    }
    if s.setup {
        return is_one(name, HARMLESS_IN_SETUP);
    }
    // Two clicks open it, whatever that is.
    if twice {
        return t.kind == Kind::Cell && s.sheet;
    }
    if t.kind == Kind::Link {
        return host_of(&t.link).is_some_and(|h| t.link.contains("://") && c.has_host(&h)) && !carries(&t.link) || opens_result(l, c, t);
    }
    let opens = is_one(name, &["open", "فتح"]);
    if opens && s.files {
        return marked(l) == Some(Go::Now);
    }
    let own = !s.web || s.office;
    if (opens || is_one(name, &["save", "حفظ", "select folder"])) && own && !s.others() {
        let mut named = around(l, t.layer).filter(|f| file_name(l, f)).peekable();
        return if named.peek().is_some() { named.all(|f| named_file(l, f) == Go::Now) } else { is_one(name, WORKS) || opens && !dialog(l, t.layer) };
    }
    is_one(name, SHOWS)
        || refuses(&t.name)
        || moves(l, s, t, name)
        || !s.web && !s.others() && is_one(name, TABS)
        || own && !s.others() && is_one(name, WORKS)
        || s.calculator
        || s.drawing && thickness(&t.name)
        // Windows says that it is only chosen or opened, and it is done in no other way. On a page it is the page that says so.
        || t.does != Does::Unknown && !s.web && !s.others()
        || t.kind == Kind::Tab && t.does == Does::Selects
        || t.kind == Kind::Cell && s.sheet
        || he_said(c, name)
}
/// "8px": how thick a line is.
fn thickness(name: &str) -> bool {
    low(name.trim()).strip_suffix("px").is_some_and(|n| (1..=3).contains(&n.trim().len()) && n.trim().chars().all(|c| c.is_ascii_digit()))
}
/// The strictest of all that could be pressed there. With nothing there nobody knows what it does.
fn strictest(l: &Look, s: Spot, c: &Scope, layer: u32, only: impl Fn(&Thing) -> bool) -> Go {
    around(l, layer).filter(|t| matches!(t.kind, Kind::Button | Kind::MenuItem | Kind::Link | Kind::Checkbox | Kind::Tab) && only(t)).map(|t| press(l, s, c, t, false)).reduce(Go::and).unwrap_or(UNSURE)
}

/// Whose page it is that is seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    /// It is no page, or one of the browser itself.
    None,
    Host(String),
    /// There is a page, and nobody can tell for certain whose.
    Unknown,
}
/// The host of the page in this window: what stands in the browser's own address line, which no page can write into, as long as
/// the browser says the same of the page itself. While somebody writes in that line the two differ, and then it is unknown.
/// A program that shows a page has no such line; there the page's own address is asked about like any other.
pub fn whose(l: &Look) -> Whose {
    let page = l.pages.first();
    if !browser(l) {
        return page.and_then(|p| if p.contains("://") { host_of(p) } else { None }).map_or(Whose::None, Whose::Host);
    }
    let mut lines = l.things.iter().filter(|t| address_line(l, t));
    let line = match (lines.next(), lines.next()) {
        (Some(t), None) if !t.more => t.value.trim(),
        _ => return Whose::Unknown,
    };
    let Some(page) = page else { return Whose::Unknown };
    let Some(host) = taken_apart(page).map(|p| p.0) else {
        // An empty tab. Its line is empty, or says the same.
        let own = !page.to_lowercase().starts_with("file:") && (line.is_empty() || page.trim_end_matches('/').eq_ignore_ascii_case(line.trim_end_matches('/')));
        return if own && page_door(page) == Door::Open { Whose::None } else { Whose::Unknown };
    };
    // Browsers leave `www.` out of the line.
    let bare = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_string();
    match host_of(line) {
        Some(h) if !line.contains(char::is_whitespace) && !host.is_empty() && bare(&h) == bare(&host) => Whose::Host(host),
        _ => Whose::Unknown,
    }
}
/// Something is done on this page: only on one of his.
fn on_page(l: &Look, c: &Scope) -> Go {
    match whose(l) {
        Whose::None => Go::Now,
        Whose::Host(h) if c.has_host(&h) || of_program(l, c, &h) => Go::Now,
        _ => Go::Ask(Why::Leaves),
    }
}
/// A program that is made like a page shows its own: Spotify is `xpui.app.spotify.com`. That one belongs to the program, and the
/// program he has named. The name has to stand right in front of the end of the host, where only the site itself can put it.
fn of_program(l: &Look, c: &Scope, host: &str) -> bool {
    let name: String = low(&l.program).chars().filter(|c| c.is_alphanumeric()).collect();
    let labels: Vec<&str> = host.split('.').collect();
    !browser(l) && name.chars().count() >= 4 && super::plain_host(host) && labels.len() >= 2 && labels[labels.len() - 2] == name && labels[labels.len() - 1] == "com" && program(&l.exe) == name && c.has(&l.program)
}
/// He said yes to this action. Where he was asked because it leaves for somewhere else, that place alone is his from now on.
pub fn allowed(c: &mut Scope, d: &Do, go: Go, l: &Look) {
    if let (Do::Drag { .. }, UNSURE, true, Some(t)) = (d, go, unnamed(l), &l.canvas) {
        c.draws = Some(Drawing { canvas: t.id.clone(), title: l.title.clone(), dialogs: titled(l) });
        c.drew = true;
    }
    if go != Go::Ask(Why::Leaves) {
        return;
    }
    if let Do::Open(name) = d {
        return c.allow(name);
    }
    let typed = l.focus().filter(|t| *d == Do::Key(Key::Enter) && address_line(l, t)).and_then(|t| host_of(&t.value));
    let host = typed.or(match whose(l) {
        Whose::Host(h) => Some(h),
        _ => None,
    });
    c.hosts.extend(host);
}

/// The line of a browser in which addresses are written. Never one that a page has made.
fn address_line(l: &Look, t: &Thing) -> bool {
    let w = words(&t.name);
    browser(l) && !t.page && t.kind.takes_text() && t.layer == 0 && (has(&w, "address") || has(&w, "address bar") || has(&w, "شريط العناوين") || has(&w, "url"))
}
/// A field to look for something: that is all it is called, and nothing is sent from it.
fn searches(t: &Thing) -> bool {
    let w = words(&t.name);
    let asks = |w: &String| ["search", "find", "filter", "بحث", "ابحث", "دور"].contains(&w.as_str());
    let named = w.first().is_some_and(asks) || w.last().is_some_and(asks);
    named && w.len() <= 5 && !to_others(t) && !secret_name(&t.name) && by_words(&w, Spot::default()) == Go::Now
}
/// Somebody else reads what is written there.
fn to_others(t: &Thing) -> bool {
    let w = words(&t.name);
    ["message", "reply", "comment", "chat", "write a", "ask anything", "ask", "post", "tweet", "what's happening", "رساله", "تعليق", "رد", "اكتب رساله", "اكتب تعليق"].iter().any(|p| has(&w, p))
}
/// The next key takes the place of what is marked, and nobody can tell that nothing is.
fn overwrites(t: &Thing) -> bool {
    (t.lines || matches!(t.kind, Kind::Document | Kind::Cell)) && !t.value.trim().is_empty() && t.marked != Some(false)
}
/// What Enter does with the keyboard at this thing.
fn enter(l: &Look, s: Spot, c: &Scope, t: Option<&Thing>) -> Go {
    let top = l.things.iter().map(|t| t.layer).max().unwrap_or(0);
    let Some(t) = t else {
        // Nobody knows where it lands.
        return strictest(l, s, c, top, |_| true).and(UNSURE);
    };
    if s.files && t.kind == Kind::Cell || !t.kind.takes_text() {
        return press(l, s, c, t, matches!(t.kind, Kind::ListItem | Kind::TreeItem | Kind::Cell));
    }
    if signs_in(l, t.layer) || t.secret || secret_name(called(l, t)) {
        return SIGNS;
    }
    if address_line(l, t) {
        return address(l, c, &t.value);
    }
    if bar(l, t) == Some(Bar::Name) {
        return if to_a_cell(&t.value) { Go::Now } else { UNSURE };
    }
    if calculates(l, s, t) && !sums::stays(&t.value) {
        return REACHES;
    }
    if file_name(l, t) {
        return named_file(l, t).and(strictest(l, s, c, t.layer, |b| b.kind == Kind::Button && is_one(&words(&b.name), &["save", "open", "select folder", "حفظ", "فتح"])));
    }
    if searches(t) && !s.setup {
        // In some of them an address leads there, like in the browser's own.
        return if s.web { address(l, c, &t.value) } else { Go::Now };
    }
    if to_others(t) || s.others() {
        return SENDS;
    }
    if s.files {
        return if renames(l, s, t) { renamed(l, t) } else { folder_line(t) };
    }
    if s.web && !s.office {
        // It sends the form.
        return SENDS;
    }
    if dialog(l, t.layer) || s.setup {
        // It presses the button of the dialog, whichever that is.
        return strictest(l, s, c, t.layer, |b| b.kind == Kind::Button && !is_one(&words(&b.name), HARMLESS_IN_SETUP));
    }
    if overwrites(t) {
        return DESTROYS;
    }
    if t.lines && (s.writer || s.office) || (t.kind == Kind::Cell || has(&words(&t.name), "formula bar")) && s.sheet && !t.more || s.calculator { Go::Now } else { UNSURE }
}
/// An address that is written and gone to.
fn address(l: &Look, c: &Scope, value: &str) -> Go {
    let v = value.trim();
    let first = v.split_whitespace().next().unwrap_or("");
    let one = first == v;
    // The other dots are read as one, and so is what is written as `%2e`.
    let looks = first.eq_ignore_ascii_case("localhost") || v.contains(breaks) || v.contains("://") || first.contains(['/', '\\', ':']) || one && first.contains(['.', '%', '\u{3002}', '\u{ff0e}', '\u{ff61}']);
    if !looks {
        return Go::Now;
    }
    match page_door(v) {
        Door::Shut(o) => return Go::Never(o),
        Door::Look | Door::Open => {}
    }
    // It can do something by being gone to, and what stands behind the host can carry away what was read somewhere.
    if one && searched(v).is_some_and(|q| !q.more && his_words(&c.said, &q.words)) {
        return Go::Now;
    }
    if one && (c.wrote_address(v) || knows_way(l, c, v)) && !acts(v) && !fetches(v) { Go::Now } else { Go::Ask(Why::Leaves) }
}
/// Another address stands in the way of this one, so it can lead on to there. One that cannot be taken apart may have anything in it.
fn carries(link: &str) -> bool {
    let Some((.., rest)) = super::parts(link) else { return true };
    let way = unescaped(&unescaped(&rest)).to_lowercase();
    ["://", "=//", "http:", "https:"].iter().any(|s| way.contains(s))
}
/// What is looked for at this address, where it is one of a site that is there to search with.
struct Searched {
    words: String,
    /// There is more in it than what is looked for.
    more: bool,
}
fn searched(address: &str) -> Option<Searched> {
    const ENGINES: &[(&str, &str)] = &[("google.com", "/search"), ("bing.com", "/search"), ("duckduckgo.com", ""), ("search.brave.com", "/search")];
    let (plain, host, rest) = super::parts(address)?;
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let (way, asked) = rest.split_once('?')?;
    if plain || !ENGINES.contains(&(host, way.trim_end_matches('/'))) {
        return None;
    }
    let (asked, behind) = asked.split_once('#').map_or((asked, false), |(a, _)| (a, true));
    let all: Vec<&str> = asked.split('&').collect();
    let mut q = all.iter().filter_map(|p| p.strip_prefix("q="));
    let (q, None) = (q.next()?, q.next()) else { return None };
    Some(Searched { words: unescaped(&q.replace('+', " ")), more: behind || all.len() > 1 })
}
/// Nothing but his own words, in his order: no other word, and no sign that could be one for the site.
fn his_words(said: &str, q: &str) -> bool {
    let parted = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let mut his = parted(said).into_iter();
    let w = parted(q);
    !w.is_empty() && q.chars().all(|c| c.is_alphanumeric() || c == ' ') && w.iter().all(|w| his.any(|h| h == *w))
}
/// A plain link among what was found for his own words, where he has said that one of them is to be opened. Not one of the site itself,
/// which leads on to somewhere else, and no advertisement.
fn opens_result(l: &Look, c: &Scope, t: &Thing) -> bool {
    const ASKED: &[&str] = &["result", "results", "link", "نتيجه", "النتيجه", "نتايج", "النتايج", "لينك", "اللينك", "رابط", "الرابط"];
    let on_results = whose(l) != Whose::Unknown && l.pages.first().and_then(|p| searched(p)).is_some_and(|q| his_words(&c.said, &q.words));
    if !browser(l) || !on_results || t.kind != Kind::Link || !t.page || t.layer != 0 || !words(&c.said).iter().any(|w| ASKED.contains(&w.as_str())) {
        return false;
    }
    let Some((plain, host, rest)) = super::parts(&t.link).filter(|_| t.link.contains("://")) else { return false };
    let of = |site: &str| host == site || host.ends_with(&format!(".{site}"));
    let own = l.pages.first().and_then(|p| host_of(p)).is_none_or(|h| of(h.strip_prefix("www.").unwrap_or(&h)));
    let sells = ["google.com", "googleadservices.com", "doubleclick.net", "bing.com", "duckduckgo.com"].iter().any(|s| of(s));
    let rest = rest.split_once("#:~:text=").map_or(rest.as_str(), |(r, _)| r);
    !plain && !own && !sells && !rest.contains(['?', '#', '@', ';']) && !acts(&t.link) && !fetches(&t.link) && page_door(&t.link) == Door::Open
}
/// An address on a site that he only named, or said yes to once: the site itself, a way made of his own words, or one to which a link
/// leads on the page that he is on. Never without the lock in front of it, and never one that leads on to somewhere else.
fn knows_way(l: &Look, c: &Scope, address: &str) -> bool {
    const ON: &[&str] = &["url", "amp", "redirect", "redir", "link", "out", "goto", "away", "forward", "proxy", "translate", "cache"];
    let Some((plain, host, rest)) = super::parts(address) else { return false };
    if plain || !c.knows_host(&host) {
        return false;
    }
    if rest.is_empty() {
        return true;
    }
    if !rest.starts_with('/') || rest.chars().count() > 100 || words(&rest).iter().any(|w| ON.contains(&w.as_str())) {
        return false;
    }
    if his_way(&c.said, &rest[1..]) {
        return true;
    }
    // A dot is in the name of another host, and `%` or a second stroke hides something.
    if rest.contains(['?', '#', '%', '\\', '.', ':', '@', ';', '=', '&']) || rest.contains("//") {
        return false;
    }
    let linked = |t: &Thing| t.page && t.kind == Kind::Link && t.link.contains("://") && super::parts(&t.link).is_some_and(|(p, h, r)| !p && h == host && r == rest);
    l.things.iter().any(linked)
}
/// Whether this way is made of nothing but what he said, sign by sign, so that nothing else can be put into it: every part is a run of
/// his words in his order, with one and the same sign between them, all small or each with a large letter in front. No word stands
/// there more often than he said it.
fn his_way(said: &str, way: &str) -> bool {
    // The first part can be one of these.
    const SMALL: &[&str] = &["wiki", "en", "search"];
    let his: Vec<String> = said.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let large = |w: &str| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    };
    let parts: Vec<&str> = way.split('/').collect();
    let own = &parts[usize::from(SMALL.contains(&parts[0]))..];
    let fits = |sign: &str| {
        let all: Vec<Vec<&str>> = own.iter().map(|p| p.split(sign).collect()).collect();
        let run = |p: &Vec<&str>| his.windows(p.len()).any(|h| p.iter().zip(h).all(|(a, b)| a == b) || p.iter().zip(h).all(|(a, b)| *a == large(b)));
        let often = |w: &str| all.iter().flatten().filter(|x| x.to_lowercase() == w).count() <= his.iter().filter(|x| *x == w).count();
        all.iter().all(run) && all.iter().flatten().all(|w| often(&w.to_lowercase()))
    };
    parts.len() <= 4 && ["_", "-", "%20"].iter().any(|s| fits(s))
}
fn key(l: &Look, s: Spot, c: &Scope, k: Key) -> Go {
    let f = l.focus();
    let writes = f.is_some_and(|t| t.kind.takes_text() && !(s.files && t.kind == Kind::Cell));
    // It takes the place of whatever is marked, or takes it away.
    let changes = |t: Option<&Thing>| if t.is_some_and(overwrites) { DESTROYS } else { Go::Now };
    match k {
        Key::Enter => enter(l, s, c, f),
        Key::Space => match f {
            Some(_) if writes => changes(f),
            Some(t) => press(l, s, c, t, false),
            None => enter(l, s, c, None),
        },
        Key::Delete | Key::Backspace if writes => changes(f),
        Key::Delete => DESTROYS,
        // One folder up.
        Key::Backspace => if s.files { Go::Now } else if s.mail { DESTROYS } else { UNSURE },
        Key::Ctrl('v') => match (&l.clip, f) {
            (None, _) => Go::Ask(Why::Pastes),
            // It is judged like the same text typed there.
            (Some(p), Some(t)) if writes => {
                let hidden = p.more && (calculates(l, s, t) || p.text.is_empty());
                self::writes(l, s, c, t, &p.text, true).and(if hidden { UNSURE } else { changes(f) })
            }
            // Files, into a folder where they do nothing by themselves.
            _ => if s.files && known_folder(&l.folder) { Go::Now } else { UNSURE },
        },
        Key::Ctrl('x') if writes => changes(f),
        Key::Ctrl('d') if s.files || s.mail => DESTROYS,
        Key::Ctrl('w' | 'q') | Key::CtrlShift('w' | 'q') => {
            let said = words(&c.said);
            let asked = ["close", "quit", "exit", "اقفل", "قفل", "اغلق", "اغلاق"].iter().any(|p| has(&said, p));
            if asked && !unsaved(l) && k == Key::Ctrl('w') { Go::Now } else { Go::Ask(Why::Closes) }
        }
        // They are the same in every program: mark all, copy, find.
        Key::Ctrl('a' | 'c' | 'f') => Go::Now,
        // What was done last with files may have been done by him.
        Key::Ctrl('z') => if s.files { UNSURE } else { Go::Now },
        Key::Ctrl(_) | Key::CtrlShift(_) if s.others() || s.setup => UNSURE,
        Key::Ctrl('s' | 'n' | 'o' | 'p') | Key::CtrlShift('s') if !s.files => Go::Now,
        Key::Ctrl('b' | 'i' | 'u' | 'y') if s.writer || s.sheet || s.office => Go::Now,
        Key::Ctrl('t' | 'l' | '1'..='9') | Key::F(5 | 11) if browser(l) => Go::Now,
        Key::F(5) | Key::CtrlShift('n') if s.files => Go::Now,
        Key::F(2) if s.files || s.sheet => Go::Now,
        // It presses whatever has this letter underlined, and that can be anything with the letter in its name.
        Key::Alt(a) => {
            let top = l.things.iter().map(|t| t.layer).max().unwrap_or(0);
            strictest(l, s, c, top, |t| low(&t.name).contains(a)).and(UNSURE)
        }
        // They only move, except where they choose.
        Key::Arrow(_) | Key::Home | Key::End | Key::PageUp | Key::PageDown => match f {
            Some(t) if matches!(t.kind, Kind::Radio | Kind::Combo | Kind::Slider) => press(l, s, c, t, false),
            _ => Go::Now,
        },
        Key::Tab | Key::BackTab | Key::Escape => Go::Now,
        Key::Ctrl(_) | Key::CtrlShift(_) | Key::F(_) => UNSURE,
    }
}
/// Signs that end a line or leave a field, whatever a program makes of them.
pub fn breaks(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}
fn writes(l: &Look, s: Spot, c: &Scope, t: &Thing, text: &str, add: bool) -> Go {
    let out = stands(l, s, c, t, text, add);
    if !cell(s, t) {
        return out;
    }
    // The Enter behind it is a part of it. What was there before is judged already.
    let whole = if add { format!("{}{text}", t.value) } else { text.to_string() };
    out.and(enter(l, s, c, Some(&Thing { value: whole, more: add && t.more, marked: Some(false), real: None, ..t.clone() })))
}
/// What it means that this text stands there.
fn stands(l: &Look, s: Spot, c: &Scope, t: &Thing, text: &str, add: bool) -> Go {
    // The name counts together with what would stand there, and so does the text in front of a field that has no name.
    let (name, then) = (called(l, t), if add { format!("{}{text}", t.value) } else { text.to_string() });
    if t.secret || secret_name(name) || hides(text) || hides(&format!("{}{text}", t.value)) && !hides(&t.value) || both(name, &then) || both(name, text) {
        return Go::Never(Own::Secret);
    }
    if signs_in(l, t.layer) {
        return SIGNS;
    }
    let whole = if add { format!("{}{text}", t.value) } else { text.to_string() };
    if calculates(l, s, t) && !address_line(l, t) && (!sums::stays(&whole) || !sums::stays(text) || add && (t.more || !sums::pieces(text))) {
        return REACHES;
    }
    if renames(l, s, t) {
        // It is called so as soon as the keyboard goes anywhere else.
        return if !add && names_new(l, s, c, t, text) { Go::Now } else { renamed(l, &Thing { value: whole, ..t.clone() }) };
    }
    if let Some(i) = text.find(breaks) {
        // Only a true line break, and only where it is known to stay one. Anywhere else it is Enter, with what stands before it.
        let stays = t.lines && (s.writer || s.office) && !to_others(t) && !s.others() && text.chars().all(|c| c == '\n' || !breaks(c));
        if !stays {
            let value = if add { format!("{}{}", t.value, &text[..i]) } else { text[..i].to_string() };
            // Whether that is a folder was not looked at.
            let then = Thing { value, real: None, ..t.clone() };
            return enter(l, s, c, Some(&then)).and(UNSURE);
        }
    }
    // What is there already would be gone.
    let old = t.value.trim();
    let long = t.lines || matches!(t.kind, Kind::Document | Kind::Cell);
    if !add && long && (t.more || !old.is_empty() && !text.contains(old)) {
        return DESTROYS;
    }
    // What calculates something there is his work, also where the new text begins with it.
    if formula(t) {
        return UNSURE;
    }
    // It stands in the field, and nothing happens before Enter or a button. Of what is there already all has to be known, and he has
    // to want it there.
    if add && t.more || t.lines && t.layer == 0 && his_text(l, s, c) { UNSURE } else { Go::Now }
}
/// What can be told of a place in a picture: what is there by the window's own account. Of several the strictest counts. It is
/// always asked about: it is a real click, and only a picture says what it is for.
fn point(l: &Look, s: Spot, c: &Scope, x: u32, y: u32, what: &str) -> Go {
    let Some(p) = l.on_screen(x, y) else { return Go::Ask(Why::Unsure) };
    // A click does all that a click does there. That it would only be chosen or opened is true of the other way alone.
    let named = l.beneath(p).into_iter().fold(Go::Now, |g, t| g.and(press(l, s, c, &Thing { does: Does::Unknown, ..t.clone() }, false)));
    let said = by_words(&words(what), s).and(if amount(what) { BUYS } else { Go::Now });
    // In the drawing that he said yes to it is one more part of that: to fill the roof with a colour, say.
    if on_canvas(l, p) && his_drawing(l, c) {
        return said;
    }
    // What the helper calls it can speak against it, and proves nothing.
    named.and(said).and(UNSURE)
}

/// A picture that was never saved, by the title of its window. A file has a name, and then somebody may want to keep it as it is.
fn untitled(l: &Look) -> bool {
    let title = clean(&l.title);
    let name = title.rsplit_once(" - ").map_or("", |(n, _)| n).trim_matches(|c: char| c == '*' || c.is_whitespace());
    ["untitled", "بلا عنوان", "بدون عنوان"].contains(&name.to_lowercase().as_str())
}
/// It has no name now, and had none from the start of this flight. A title like that alone is no proof: a file can be called
/// "Untitled.png", with its ending hidden.
fn unnamed(l: &Look) -> bool {
    l.fresh && untitled(l)
}
/// Where a drag begins and ends on the screen. Only on the canvas of a program to draw with, and with nothing else at either end:
/// everywhere else a drag moves files, makes windows larger or shoves things about.
pub fn stroke(l: &Look, from: (u32, u32), to: (u32, u32)) -> Result<[(i32, i32); 2], &'static str> {
    if !spot(l).drawing {
        return Err("a drag is only for a program to draw with");
    }
    let Some(c) = &l.canvas else { return Err("the canvas cannot be told from the rest of this window, so nothing is drawn") };
    let (Some(a), Some(b)) = (l.on_screen(from.0, from.1), l.on_screen(to.0, to.1)) else { return Err("there is no picture, or an end of the drag is outside of it") };
    if a == b {
        return Err("a drag has to go somewhere");
    }
    if ![a, b].into_iter().all(|p| inside(c, p)) {
        return Err("both ends of a drag have to be on the canvas");
    }
    if ![a, b].into_iter().all(|p| on_canvas(l, p)) {
        return Err("something else lies at an end of the drag");
    }
    Ok([a, b])
}
fn inside(t: &Thing, p: (i32, i32)) -> bool {
    (t.place.0..t.place.2).contains(&p.0) && (t.place.1..t.place.3).contains(&p.1)
}
/// On the canvas of a program to draw with, and nothing else lies there.
fn on_canvas(l: &Look, p: (i32, i32)) -> bool {
    spot(l).drawing && l.canvas.as_ref().is_some_and(|c| inside(c, p) && !l.is_unread(p) && l.beneath(p).iter().all(|t| t.id == c.id && !c.id.is_empty()))
}
/// The one without a name that he has said yes to, whole.
fn his_drawing(l: &Look, c: &Scope) -> bool {
    unnamed(l) && l.canvas.as_ref().is_some_and(|t| !t.id.is_empty() && c.draws.as_ref().is_some_and(|d| d.canvas == t.id))
}
/// A line or a shape. In a picture without a name his first yes is for the whole drawing, in a file every one is asked about.
fn drags(l: &Look, s: Spot, c: &Scope, from: (u32, u32), to: (u32, u32), what: &str) -> Go {
    let his = stroke(l, from, to).is_ok() && his_drawing(l, c);
    // As with a point: what the helper calls it can only speak against it.
    let said = by_words(&words(what), s).and(if amount(what) { BUYS } else { Go::Now });
    said.and(if his { Go::Now } else { UNSURE })
}
/// Whether the helper gets a picture of this window, and what it is told about it: where the window says nearly nothing about itself,
/// and where something is drawn.
pub fn pictured(l: &Look) -> Option<&'static str> {
    if l.few() {
        return Some("This window cannot be read, so its picture is in this message. Use \"point\".");
    }
    (spot(l).drawing && l.canvas.is_some()).then_some("The picture of this window is in this message, for what is drawn in it. Press what is in the list by its number, and draw with \"drag\".")
}

/// Whether this can be done at all with what is on the window: the numbers are there, and nothing is typed into a button.
pub fn fits(d: &Do, l: &Look, thing: impl Fn(usize) -> Option<usize>) -> Result<(), &'static str> {
    let t = match d.at() {
        Some(n) => Some(thing(n).and_then(|i| l.things.get(i)).ok_or("there is no such number")?),
        None => None,
    };
    if drive(l.folder.trim()) && makes_folder(d, l, &thing) {
        return Err("make a new folder with \"folder\" and its name, and with nothing else");
    }
    above_the_table(d, l, t)?;
    match (d, t) {
        (Do::Folder(n), _) => can_make(l, n),
        (Do::Type { .. }, Some(t)) if !t.kind.takes_text() => Err("nothing can be written there"),
        (Do::Type { text, .. }, Some(t)) if !t.lines && text.contains(breaks) => Err("this field has one line: leave the line breaks out, and use the key enter by itself"),
        (Do::Check { .. }, Some(t)) if t.on.is_none() => Err("it cannot be switched on or off"),
        (Do::Choose { item: Some(_), .. }, Some(t)) if !matches!(t.kind, Kind::Combo | Kind::ListItem | Kind::TreeItem | Kind::Edit | Kind::Button | Kind::MenuItem) => Err("it has no entries"),
        (Do::Point { x, y, .. }, _) if l.on_screen(*x, *y).is_none() => Err("there is no picture, or the point is outside of it"),
        (Do::Point { x, y, .. }, _) if l.on_screen(*x, *y).is_some_and(|p| l.is_unread(p)) => Err("that part of the page is not read, so nothing is done there"),
        (Do::Drag { from, to, .. }, _) => stroke(l, *from, *to).map(|_| ()),
        (Do::Key(k), _) if l.unread.iter().any(|u| u.focused) && !(browser(l) && matches!(k, Key::Ctrl('t' | 'l'))) => Err("the keyboard is in a part of the page that is not read: press something else first"),
        _ => Ok(()),
    }
}

/// What becomes of this action. `thing`: the place of a number in `Look::things`.
pub fn go(d: &Do, risky: bool, l: &Look, c: &Scope, thing: impl Fn(usize) -> Option<usize>) -> Go {
    let out = judged(d, l, c, thing);
    // The helper can only make it stricter.
    if risky { out.and(Go::Ask(Why::Unsure)) } else { out }
}
fn judged(d: &Do, l: &Look, c: &Scope, thing: impl Fn(usize) -> Option<usize>) -> Go {
    if let Do::Open(name) = d {
        return match door_of_name(name) {
            Door::Shut(o) => Go::Never(o),
            _ if c.opens(name) => Go::Now,
            _ => Go::Ask(Why::Leaves),
        };
    }
    match door(l) {
        Door::Shut(o) => return Go::Never(o),
        // Another page beside it is no part of it.
        Door::Look if !(matches!(d, Do::Scroll { .. } | Do::Wait(_)) || browser(l) && *d == Do::Key(Key::Ctrl('t'))) => return Go::Never(Own::Messenger),
        _ => {}
    }
    let s = spot(l);
    // One that is not there is not done, and until then it is not harmless.
    let at = d.at().map(|n| thing(n).and_then(|i| l.things.get(i)));
    let t = match at {
        Some(None) => return Go::Ask(Why::Unsure),
        Some(t) => t,
        None => None,
    };
    // The browser's own line is where one leaves from, and Enter in it is judged by what stands there.
    let line = t.is_some_and(|t| address_line(l, t)) || matches!(d, Do::Key(_)) && l.focus().is_some_and(|t| address_line(l, t));
    let result = matches!(d, Do::Press(_)) && t.is_some_and(|t| opens_result(l, c, t));
    let page = if line || result || leaves_page(l, d, t) || matches!(d, Do::Wait(_) | Do::Scroll { .. }) { Go::Now } else { on_page(l, c) };
    done_here(d, l, s, c, t).and(page).and(saves_drawing(d, l, s, c, t))
}
fn done_here(d: &Do, l: &Look, s: Spot, c: &Scope, t: Option<&Thing>) -> Go {
    match (d, t) {
        (Do::Wait(_) | Do::Scroll { .. } | Do::Right(_), _) => Go::Now,
        (Do::Press(_) | Do::Check { .. }, Some(t)) => press(l, s, c, t, false),
        (Do::Double(_), Some(t)) => press(l, s, c, t, true),
        (Do::Choose { item, .. }, Some(t)) => match item {
            // One of the entries of a list that is only there to choose from.
            Some(i) if matches!(t.kind, Kind::Combo | Kind::Edit) && t.does == Does::Opens && !s.web => {
                let entry = Thing { kind: Kind::ListItem, name: i.clone(), layer: t.layer, does: Does::Selects, ..Default::default() };
                against(l, s, &entry, &words(i)).and(if s.others() { UNSURE } else { Go::Now })
            }
            Some(i) => press(l, s, c, t, false).and(press(l, s, c, &Thing { kind: Kind::MenuItem, name: i.clone(), layer: t.layer, ..Default::default() }, false)),
            None => press(l, s, c, t, false),
        },
        (Do::Type { text, add, .. }, Some(t)) => writes(l, s, c, t, text, *add),
        (Do::Key(k), _) => key(l, s, c, *k),
        (Do::Point { x, y, what }, _) => point(l, s, c, *x, *y, what),
        (Do::Folder(n), _) => new_folder(l, c, n),
        (Do::Drag { from, to, what }, _) => drags(l, s, c, *from, *to, what),
        _ => Go::Ask(Why::Unsure),
    }
}

/// An action in words: `text` for him, `whole` with everything that must not have changed between his yes and the doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub text: String,
    pub whole: String,
}
/// The ending that Windows does not show.
fn truly(t: &Thing) -> String {
    match &t.real {
        Some(Real::File(e)) if !e.is_empty() && !t.name.to_lowercase().ends_with(&format!(".{e}")) => format!(" ({})", tr("really a .{} file").replacen("{}", e, 1)),
        Some(_) => String::new(),
        None => format!(" ({})", tr("I can't tell what kind of file it is")),
    }
}
/// Fields whose content goes along when something is sent.
fn letter(l: &Look, layer: u32) -> Option<Vec<(String, String)>> {
    let mut v: Vec<(String, String)> = vec![];
    for t in around(l, layer).filter(|t| t.kind.takes_text() && !t.secret && !address_line(l, t) && !searches(t)) {
        // What cannot be read whole cannot be shown whole.
        if t.more {
            return None;
        }
        if !t.value.trim().is_empty() {
            v.push((t.name.clone(), t.value.clone()));
        }
    }
    // Whom it goes to is often a little box with a name in it and no field.
    let mut to: Vec<String> = around(l, layer).filter(|t| !t.kind.takes_text() && t.name.contains('@') && t.name.chars().count() < 120).map(|t| clean(&t.name)).collect();
    to.dedup();
    if to.len() <= 8 {
        v.extend(to.into_iter().map(|t| (String::new(), t)));
    }
    Some(v)
}
/// The whole host it is about, never a part of it.
fn place(l: &Look, d: &Do) -> String {
    let typed = l.focus().filter(|t| *d == Do::Key(Key::Enter) && address_line(l, t)).map(|t| host_of(&t.value));
    let host = match (typed, whose(l)) {
        (Some(h), _) => h,
        (None, Whose::Host(h)) => Some(h),
        (None, Whose::None) => return String::new(),
        (None, Whose::Unknown) => None,
    };
    match host {
        Some(h) if super::plain_host(&h) => format!(" ({h})"),
        Some(h) => format!(" ({h}, {})", tr("an address with unusual letters")),
        None => format!(" ({})", tr("I can't read the address of this page")),
    }
}
/// Where this link leads: its true host, whatever stands in front of that, and the way there. The host is never hidden.
fn leads(t: &Thing, say: impl Fn(&str) -> String) -> String {
    let link = clean(&t.link);
    if link.trim().is_empty() {
        return tr("I can't tell where it leads").into();
    }
    let to = match (link.split_once("://"), host_of(&link)) {
        (Some((scheme, rest)), Some(h)) => {
            let way = rest.find(['/', '\\', '?', '#']).map_or("", |i| &rest[i..]);
            let odd = if super::plain_host(&h) { String::new() } else { format!(" ({})", tr("an address with unusual letters")) };
            format!("{scheme}://{h}{}{odd}", if way.is_empty() { String::new() } else { say(way) })
        }
        _ => say(&link),
    };
    tr("It leads to {}").replacen("{}", &to, 1)
}
/// What is really pressed: what has the keyboard, or what lies under the point. Several: one of them.
fn targets<'a>(d: &Do, l: &'a Look, t: Option<&'a Thing>) -> Vec<&'a Thing> {
    match d {
        Do::Key(Key::Enter | Key::Space) => l.focus().into_iter().collect(),
        Do::Point { x, y, .. } => l.on_screen(*x, *y).map_or(vec![], |p| l.beneath(p)),
        _ => t.into_iter().collect(),
    }
}
/// How something at a point is called: by the window, and with what it is.
fn at_a_point(t: &Thing, say: impl Fn(&str) -> String) -> String {
    let name = say(&t.name);
    if name.trim().is_empty() && !t.kind.takes_text() {
        return tr("something without a name").into();
    }
    if name.trim().is_empty() { t.kind.word().into() } else { format!("\u{201c}{name}\u{201d} ({})", t.kind.word()) }
}
fn in_program(l: &Look) -> String {
    let p = clean(&l.program);
    tr("in {}").replacen("{}", &if p.trim().is_empty() { program(&l.exe) } else { p }, 1)
}
/// What will happen, by the window's own words and never by those of the helper. `None`: it cannot be shown whole, and then he
/// is not asked and it is not done.
pub fn shown(d: &Do, go: Go, l: &Look, thing: impl Fn(usize) -> Option<usize>) -> Option<Shown> {
    if let (Do::Open(n), Go::Ask(Why::Unsure)) = (d, go) {
        return Some(Shown { text: tr("Open {}").replacen("{}", n, 1), whole: n.clone() });
    }
    if let Do::Open(n) = d {
        return Some(Shown { text: tr("Open {}, which was not in your words").replacen("{}", n, 1), whole: n.clone() });
    }
    let t = d.at().and_then(thing).and_then(|i| l.things.get(i));
    // In which program, on whose page and to where: without one of these he cannot say yes to it.
    let nobody = clean(&l.program).trim().is_empty() && program(&l.exe).is_empty();
    let aims = targets(d, l, t);
    let mut must: Vec<String> = aims.iter().filter(|t| t.kind == Kind::Link).map(|t| leads(t, masked_line)).collect();
    if matches!(d, Do::Point { .. }) {
        must.extend(aims.iter().map(|t| at_a_point(t, masked_line)));
    }
    must.extend([in_program(l), place(l, d)]);
    if let Do::Folder(n) = d {
        must.extend([masked_line(n), masked_line(l.folder.trim())]);
    }
    if let Do::Drag { from, to, .. } = d {
        stroke(l, *from, *to).ok()?;
        must.push(if unnamed(l) { tr("One yes is for the whole drawing").into() } else { masked_line(&l.title) });
    }
    let text = in_words(d, go, l, t, &aims, false)?;
    if nobody || !must.iter().all(|p| text.contains(p.as_str())) {
        return None;
    }
    // What is really behind the names must not have changed either.
    let real: Vec<_> = l.things.iter().filter(|x| Some(*x) == t || aims.contains(x) || x.focused || x.on == Some(true)).map(|x| (&x.name, x.kind, &x.real, &x.link)).collect();
    // Which ones they are, too: another one that has come to this place can be called the same.
    let which: Vec<_> = match d {
        Do::Point { .. } => aims.iter().map(|t| &t.id).collect(),
        Do::Drag { .. } => l.canvas.iter().map(|t| &t.id).collect(),
        _ => vec![],
    };
    // The same cell of another sheet is another one.
    let book = t.filter(|t| in_excel(l, t)).map(|_| &l.book);
    Some(Shown { text, whole: format!("{}\n{real:?}{which:?}{book:?}", in_words(d, go, l, t, &aims, true)?) })
}
/// `all`: with what is hidden from him too. Each part is masked by itself, so that a secret in one of them takes nothing of the
/// others away.
fn in_words(d: &Do, go: Go, l: &Look, t: Option<&Thing>, aims: &[&Thing], all: bool) -> Option<String> {
    let say = |s: &str| if all { clean(&s.replace('\n', " / ")) } else { masked_line(s) };
    let named = |t: &Thing| if t.name.is_empty() { t.kind.word().to_string() } else { say(&t.name) };
    // The name can be what says that the value is a secret.
    let value = |name: &str, v: &str| if !all && !v.trim().is_empty() && (secret_name(name) || both(name, v)) { HIDDEN.to_string() } else { say(v) };
    let fill = |s: &'static str, a: &str| tr(s).replacen("{}", a, 1);
    let mut line = match (d, t) {
        (Do::Press(_), Some(t)) => fill("Press \u{201c}{}\u{201d}", &named(t)),
        (Do::Double(_), Some(t)) => format!("{}{}", fill("Open \u{201c}{}\u{201d}", &named(t)), truly(t)),
        (Do::Right(_), Some(t)) => fill("Open the menu of \u{201c}{}\u{201d}", &named(t)),
        (Do::Check { on: true, .. }, Some(t)) => fill("Switch on \u{201c}{}\u{201d}", &named(t)),
        (Do::Check { on: false, .. }, Some(t)) => fill("Switch off \u{201c}{}\u{201d}", &named(t)),
        (Do::Choose { item: Some(i), .. }, _) => fill("Choose \u{201c}{}\u{201d}", &say(i)),
        (Do::Choose { .. }, Some(t)) => fill("Choose \u{201c}{}\u{201d}", &named(t)),
        (Do::Type { text, add, .. }, Some(t)) => {
            if *add && t.more {
                return None;
            }
            let whole = if *add { format!("{}{text}", t.value) } else { text.clone() };
            let at = if row_name(l, t) { fill("Rename \u{201c}{}\u{201d}", &say(&t.value)) } else { fill("Write into \u{201c}{}\u{201d}", &named(t)) };
            // What would be gone is named too.
            let old = if formula(t) { format!(". {}", fill("The formula that stands there now: {}", &value(called(l, t), &t.value))) } else { String::new() };
            format!("{at}: {}{old}", value(called(l, t), &whole))
        }
        (Do::Folder(n), _) => tr("Make the folder \u{201c}{}\u{201d} in \u{201c}{at}\u{201d}").replacen("{at}", &say(l.folder.trim()), 1).replacen("{}", &say(n), 1),
        (Do::Key(k), _) => match l.focus() {
            Some(f) => {
                let at = fill("Press the key {}", &k.word());
                if f.more {
                    return None;
                }
                let v = value(called(l, f), &f.value);
                if v.is_empty() || f.secret { format!("{at} ({})", named(f)) } else { format!("{at} ({}: {v})", named(f)) }
            }
            None => fill("Press the key {}", &k.word()),
        },
        (Do::Point { .. }, _) => match aims {
            [] => tr("Click in the picture, where I can't tell what is there").into(),
            [t] => fill("Click {}", &at_a_point(t, say)),
            // One of them gets it.
            v => fill("Click where several things overlap, so it is not clear which one it is: {}", &v.iter().map(|t| at_a_point(t, say)).collect::<Vec<_>>().join(", ")),
        },
        (Do::Drag { .. }, _) if unnamed(l) => tr("Draw in the picture that has no name yet").into(),
        (Do::Drag { .. }, _) => fill("Draw one line or shape in \u{201c}{}\u{201d}", &say(&l.title)),
        _ => return None,
    };
    line = format!("{line} {}", in_program(l));
    line += &place(l, d);
    if matches!(d, Do::Drag { .. }) && unnamed(l) {
        line += &format!(". {}", tr("One yes is for the whole drawing"));
    }
    for t in aims.iter().filter(|t| t.kind == Kind::Link) {
        line += &format!(". {}", leads(t, say));
    }
    // Its own words, and marked as that.
    if let Do::Point { what, .. } | Do::Drag { what, .. } = d {
        line += &format!(". {}", fill("Claude calls it \u{201c}{}\u{201d}", &say(what)));
    }
    if matches!(d, Do::Key(Key::Ctrl('v'))) {
        line += &match &l.clip {
            Some(p) if !p.text.is_empty() => format!(". {}: {}", tr("What is pasted"), say(&p.text)),
            _ => format!(". {}", tr("I can't tell what is pasted")),
        };
    }
    let layer = t.or(aims.first().copied()).or(l.focus()).map_or(0, |t| t.layer);
    match go {
        Go::Ask(Why::Sends) => {
            let v = letter(l, layer)?;
            // Of a key the field with the keyboard stands there already.
            let own = if matches!(d, Do::Key(_)) { l.focus().map(|f| f.name.clone()) } else { None };
            let v: Vec<String> = v.into_iter().filter(|(n, _)| own.as_ref() != Some(n) || n.is_empty()).map(|(n, t)| if n.is_empty() { say(&t) } else { format!("{}: {}", say(&n), value(&n, &t)) }).collect();
            if v.is_empty() && own.is_none() && !matches!(d, Do::Type { .. }) {
                line += &format!(". {}", tr("I can't read what it says or who gets it"));
            } else if !v.is_empty() {
                line += &format!(". {}", v.join("; "));
            }
        }
        _ if dialog(l, layer) => {
            // What the dialog asks counts where this answers it. Elsewhere it only says where that is. A menu asks nothing.
            let title = (layer as usize).checked_sub(1).and_then(|n| l.dialogs.get(n)).map_or(l.title.as_str(), String::as_str);
            let answers = match (d, t) {
                (Do::Press(_) | Do::Check { .. }, Some(t)) => matches!(t.kind, Kind::Button | Kind::Link | Kind::Checkbox | Kind::Radio) || t.kind == Kind::MenuItem && !title.trim().is_empty(),
                (Do::Key(_) | Do::Point { .. }, _) => true,
                _ => false,
            };
            let q = if all || answers { say(&asks(l, layer)) } else { say(title) };
            if !q.is_empty() && !line.ends_with(&format!(" {q}")) {
                line = crate::i18n::sentences(&[&line, &q]);
            }
        }
        Go::Ask(Why::Destroys | Why::Closes) => {
            // Which ones: what is marked.
            let v: Vec<String> = l.things.iter().filter(|x| x.on == Some(true) && matches!(x.kind, Kind::ListItem | Kind::TreeItem | Kind::Cell) && Some(*x) != t && !aims.contains(x)).map(named).collect();
            if v.len() > 12 {
                return None;
            }
            if !v.is_empty() {
                line += &format!(". {}: {}", tr("Marked there"), v.join(", "));
            }
            if matches!(go, Go::Ask(Why::Closes)) {
                line += &format!(". {}", say(&l.title));
            }
        }
        _ => {}
    }
    Some(line)
}

#[cfg(test)]
mod tests;
