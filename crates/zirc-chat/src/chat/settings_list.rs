//! Settings as every app lists it, in office words (the user's choice, 28 Nov 2026, the
//! journey canvas's S3 to S5): one ordered list of sections in groups, the person first, as
//! the page's header, then In <office> · Notifications · This phone, This Mac or This
//! browser · Privacy · Your account, and on the Mac Advanced, each group with its title, and
//! where the app has a version, a muted line at the foot ([`settings_footer`]). Every app draws
//! it its own way, a page of headed groups on the phones, a page per group beside a list of
//! them on the Mac and the web, but in this order with these titles, and shows only the
//! sections that apply to it ([`settings_sections`]). What a section holds, its rows, is
//! each app's to draw from the words the core gives it; the words several apps say alike
//! are here.
//!
//! A change applies as it's made, in every app; only typed fields, a server's, have a Save of
//! their own.
//!
//! The account is zirc.dev's alone (the user's choice, 20 Nov 2026): its one name and one
//! picture and the handle in each organisation are edited on zirc.dev's account page, which
//! every app's [`SettingsKind::Profile`] opens with [`super::EDIT_PROFILE`]. Apps keep what
//! concerns the device, and whether the person is away and whom they block; the phones keep
//! deleting the account too ([`SettingsKind::DeleteAccount`]), as the stores ask.

use serde::Serialize;
use ts_rs::TS;

/// Which app lists Settings: what applies to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum SettingsApp {
    /// zirc for Mac: everything, a server of the person's own choosing among it. Its
    /// device's group is This Mac's.
    Desktop,
    /// The phones: everything but choosing a server, which their sign-in sets.
    Phone,
    /// Web chat, in a browser: how it looks and whom the person blocks. It shows no
    /// notifications to choose among.
    Web,
}

/// The group a section is in, in the order Settings lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum SettingsGroup {
    /// The person, drawn as the page's header with no heading: their face, name and handle,
    /// and the link that edits them on zirc.dev.
    You,
    /// The office shown, by its name: `In Henrik's office`.
    Office,
    /// What notifies.
    Notifications,
    /// This device: `This phone`, `This Mac`, `This browser`.
    Device,
    /// Whom the person blocks, and the anonymous usage counts.
    Privacy,
    /// The person's zirc.dev account, the same in every office: the offices signed in to,
    /// signing out, and on the phones deleting it.
    Account,
    /// What only someone fixing something needs: a server of one's own, the Mac's alone.
    Advanced,
}

/// What a section is, which says what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum SettingsKind {
    /// The account, zirc.dev's: the page's header, with [`EDIT_ON_ZIRC_DEV`], that opens its
    /// page there, where its name, picture and handles are set and it's deleted.
    Profile,
    /// The organisations signed in to, each with the person's handle there, its connection
    /// and signing out of it; adding one, and signing out of everything; before signing in,
    /// signing in.
    Organisations,
    /// Deleting the account, for good, in the app: the phones' alone, as Apple and Google
    /// ask of an app that makes accounts (the user's choice, 19 and 20 Nov 2026).
    DeleteAccount,
    /// Whether the person is away there, and why.
    Status,
    /// Muting the organisation: nothing of it notifies.
    Mute,
    /// The organisation's keys for sealed parts of messages this device holds, and adding
    /// one a teammate handed over ([`super::sealing`]).
    Sealed,
    /// What notifies, and the system's own notification settings.
    Notifications,
    /// How the app looks: light, dark or the system's, and on a desktop how messages lay out
    /// and where code opens.
    Appearance,
    /// Who may query this machine's sessions.
    Agents,
    /// Whom the person blocks, and the anonymous usage counts.
    Privacy,
    /// A server of the person's own choosing, rather than zirc.dev's.
    Server,
}

/// A section of Settings, as every app lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SettingsSection {
    /// What it is.
    pub kind: SettingsKind,
    /// The group it's in.
    pub group: SettingsGroup,
    /// Its title.
    pub title: String,
    /// What scripts and tests find it by, whatever it's titled: `settings:<id>`.
    pub id: String,
    /// Its group's title ([`settings_group_title`]), which an app heads the group with where
    /// the group starts.
    pub group_title: String,
}

/// The account, as a word of its own (the account's menu, its page's title).
pub const SETTINGS_ACCOUNT: &str = "Account";

/// The title of the account's group.
pub const YOUR_ACCOUNT: &str = "Your account";

/// The title of the office's group while it has no name: before the first sign-in, or on a
/// server of one's own.
pub const IN_THE_OFFICE: &str = "In your office";

/// The title of the group of what only someone fixing something needs.
pub const ADVANCED_GROUP: &str = "Advanced";

/// The link under the person's name in Settings' header, which opens zirc.dev's account page.
pub const EDIT_ON_ZIRC_DEV: &str = "Edit on zirc.dev";

/// The web chat's way to the office's own settings, on zirc.dev, at the foot of its list.
pub const OFFICE_SETTINGS: &str = "Office settings";

/// Under [`OFFICE_SETTINGS`]: what's there.
pub const OFFICE_SETTINGS_NOTE: &str = "Name, rooms, history, plan: on zirc.dev";

/// On the Mac's This Mac: how a coworker comes to sit at this machine.
pub const SEAT_NOTE: &str = "Seat an agent here by telling a session \u{201c}You're <name>. Take your desk.\u{201d} \
     Its desk shows in the Office.";

/// Settings' own name: its page's title, and what opens it.
pub const SETTINGS: &str = "Settings";

/// The offices signed in to: [`SettingsKind::Organisations`]' title, and a list's or a
/// menu's of them anywhere else (the user's choice, 28 Nov 2026: offices where people read
/// it). The web page types it too where it asks which to open, drawn before its wasm is
/// loaded (`oss/web/src/App.tsx`).
pub const ORGANISATIONS: &str = "Offices";

/// Deleting the account: [`SettingsKind::DeleteAccount`]'s title, and its page's.
pub const DELETE_ACCOUNT: &str = "Delete account";

/// The server a sign-in is to: [`SettingsKind::Server`]'s title, and the label of its
/// address wherever that shows. The web page types it too on its dev sign-in, drawn before
/// its wasm is loaded (`oss/web/src/App.tsx`).
pub const SERVER: &str = "Server";

/// Adding an office, which opens zirc.dev's sign-in.
pub const ADD_ORGANISATION: &str = "Add office…";

/// [`ADD_ORGANISATION`] where it's a button's name or asks nothing first, without the
/// ellipsis.
pub const ADD_ORGANISATION_NAME: &str = "Add office";

/// Signing out of every office and zirc.dev, which asks first: a menu's item, a
/// button that opens the question. The question's title and its button are
/// [`crate::orgs::SIGN_OUT_EVERYTHING_NAME`], the same words without the ellipsis.
pub const SIGN_OUT_EVERYTHING: &str = "Sign out of everything…";

/// The system's own notification settings, which open apart.
pub const SYSTEM_NOTIFICATIONS: &str = "Notification settings…";
// The phones have no row of their own for it: their Push notifications row opens them (the
// user's choice, 4 Dec 2026: one row).

/// The switch in an organisation's Status: whether people there see the person as away.
// words-guard: a switch named Away, not a person's status
pub const AWAY: &str = "Away";

/// The field under [`AWAY`]: why, which people there see after "away:". Every app shows it
/// only while the switch is on, and keeps what was typed while it's off (the user's choice,
/// 4 Dec 2026).
pub const AWAY_WHY: &str = "Why (optional)";

/// Under [`AWAY`] and [`AWAY_WHY`]: what they do, in every app (the user's choice, 17 Nov
/// 2026).
pub const AWAY_NOTE: &str = "Others see you as away, and why, until you're back.";

/// [`AWAY_NOTE`] while this app says away but the server shows the person here.
pub const AWAY_ELSEWHERE_NOTE: &str =
    "Shown as here while another of your apps is connected and not away.";

/// The switch that mutes the organisation called `org`.
#[must_use]
pub fn mute_org(org: &str) -> String {
    format!("Mute {org}")
}

/// Under [`mute_org`]: what muting `org` does.
#[must_use]
pub fn mute_org_note(org: &str) -> String {
    format!(
        "Nothing from {org} notifies, and it leaves the app's badge. Its own count stays, in grey."
    )
}

/// What deleting the account does, naming the organisations `orgs` they'd leave: zirc.dev's
/// account page's words (web/src/app/account/page.tsx).
#[must_use]
pub fn deletion_words(orgs: &[String]) -> String {
    use std::fmt::Write as _;
    let mut words =
        "This deletes your account on zirc.dev and signs you out everywhere.".to_owned();
    if !orgs.is_empty() {
        let (its, servers) = if orgs.len() == 1 {
            ("its", "its server are")
        } else {
            ("their", "their servers are")
        };
        let _ = write!(
            words,
            " You leave {}: your machines stop working there, and your accounts on {servers} \
             deleted, so your names there are free for others. Messages you sent stay in {its} \
             history.",
            orgs.join(", ")
        );
    }
    words.push_str(" Signing up again with the same address makes a new account.");
    words
}

/// Over the field Delete account asks for the person's `email` in: what to type.
#[must_use]
pub fn type_to_confirm(email: &str) -> String {
    format!("Type {email} to confirm")
}

/// Whether `typed` is the person's `email`, as zirc.dev takes it to confirm deleting their
/// account: spaces around it and case don't matter. What enables Delete account.
#[must_use]
pub fn confirms_deletion(email: &str, typed: &str) -> bool {
    !email.is_empty() && typed.trim().eq_ignore_ascii_case(email.trim())
}

/// How the app looks, in Appearance: as the system is, or always light or dark, by the key
/// it's kept as and the words it's offered with. The system's is first, and what's kept when
/// nothing is.
pub const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];

/// One of Appearance's looks ([`THEMES`]), as every app offers it: the phones read this
/// record through `UniFFI`, the web chat as JSON.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
pub struct ThemeChoice {
    /// What it's kept as: `system`, `light` or `dark`.
    pub key: String,
    /// What Appearance offers it as.
    pub label: String,
}

/// Appearance's looks, the system's first ([`THEMES`]).
#[must_use]
pub fn themes() -> Vec<ThemeChoice> {
    THEMES
        .iter()
        .map(|(key, label)| ThemeChoice {
            key: (*key).to_owned(),
            label: (*label).to_owned(),
        })
        .collect()
}

/// Whether the app is dark with `theme` kept ([`THEMES`]) and the system `dark` or not.
#[must_use]
pub fn theme_dark(theme: Option<&str>, dark: bool) -> bool {
    match theme {
        Some("light") => false,
        Some("dark") => true,
        _ => dark,
    }
}

/// Signing out of the organisation called `org`, which asks first.
#[must_use]
pub fn sign_out_of(org: &str) -> String {
    format!("Sign out of {org}…")
}

/// The title of a group in `app`, the office's by `org`, its name, `In Henrik's office`, or
/// [`IN_THE_OFFICE`] while it has none, never a blank heading. The person's group is drawn
/// as the header, without one; its title is for screen readers and scripts.
#[must_use]
pub fn settings_group_title(group: SettingsGroup, app: SettingsApp, org: &str) -> String {
    match group {
        SettingsGroup::You => super::PROFILE.to_owned(),
        SettingsGroup::Office if org.trim().is_empty() => IN_THE_OFFICE.to_owned(),
        SettingsGroup::Office => format!("In {org}"),
        SettingsGroup::Notifications => SettingsKind::Notifications.title().to_owned(),
        SettingsGroup::Device => match app {
            SettingsApp::Desktop => "This Mac",
            SettingsApp::Phone => "This phone",
            SettingsApp::Web => "This browser",
        }
        .to_owned(),
        SettingsGroup::Privacy => SettingsKind::Privacy.title().to_owned(),
        SettingsGroup::Account => YOUR_ACCOUNT.to_owned(),
        SettingsGroup::Advanced => ADVANCED_GROUP.to_owned(),
    }
}

impl SettingsKind {
    /// Every kind, in the order Settings lists them.
    pub const ALL: [Self; 11] = [
        Self::Profile,
        Self::Status,
        Self::Mute,
        Self::Sealed,
        Self::Notifications,
        Self::Agents,
        Self::Appearance,
        Self::Privacy,
        Self::Organisations,
        Self::DeleteAccount,
        Self::Server,
    ];

    /// The group it's in.
    #[must_use]
    pub fn group(self) -> SettingsGroup {
        match self {
            Self::Profile => SettingsGroup::You,
            Self::Status | Self::Mute | Self::Sealed => SettingsGroup::Office,
            Self::Notifications => SettingsGroup::Notifications,
            Self::Agents | Self::Appearance => SettingsGroup::Device,
            Self::Privacy => SettingsGroup::Privacy,
            Self::Organisations | Self::DeleteAccount => SettingsGroup::Account,
            Self::Server => SettingsGroup::Advanced,
        }
    }

    /// Its title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Profile => super::PROFILE,
            Self::Organisations => ORGANISATIONS,
            Self::DeleteAccount => DELETE_ACCOUNT,
            Self::Status => "Status",
            Self::Mute => "Mute",
            Self::Sealed => super::sealing::SEALED_MESSAGES,
            Self::Notifications => "Notifications",
            Self::Appearance => "Appearance",
            // words-guard: the settings section for sessions (internally agents), not the
            // sidebar's part
            Self::Agents => "Sessions",
            Self::Privacy => "Privacy",
            Self::Server => SERVER,
        }
    }

    /// What scripts and tests find it by: stable whatever it's titled.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Organisations => "organisations",
            Self::DeleteAccount => "delete-account",
            Self::Status => "status",
            Self::Mute => "mute",
            Self::Sealed => "sealed",
            Self::Notifications => "notifications",
            Self::Appearance => "appearance",
            Self::Agents => "agents",
            Self::Privacy => "privacy",
            Self::Server => "server",
        }
    }

    /// Whether `app` shows it, `signed_in` to zirc.dev or not.
    #[must_use]
    pub fn applies(self, app: SettingsApp, signed_in: bool) -> bool {
        match self {
            // In a browser, the organisations are the rail's, and it notifies of nothing, so
            // there's nothing to choose.
            Self::Organisations | Self::Notifications => app != SettingsApp::Web,
            // The account's link to zirc.dev: none before signing in. Away and why, in every
            // app's Settings (the user's choice, 17 Nov 2026).
            Self::Profile | Self::Status => signed_in,
            // The phones', which the stores ask to delete an account in the app; elsewhere
            // zirc.dev's account page, which Profile opens, has it.
            Self::DeleteAccount => signed_in && app == SettingsApp::Phone,
            // What notifies of the organisation, which a browser doesn't.
            Self::Mute => signed_in && app != SettingsApp::Web,
            // Who may ask a machine's agents is its zircd's, which only a computer has (the
            // user's choice, 11 Nov 2026), as is a server of one's own.
            Self::Agents | Self::Server => app == SettingsApp::Desktop,
            // Keys are any device's, for any server; the phones' page comes with their
            // sealed parts.
            Self::Sealed => app != SettingsApp::Phone,
            // Every app's.
            Self::Appearance | Self::Privacy => true,
        }
    }
}

/// The line at Settings' foot, muted and centred, where an app has a version (the user's
/// choice, 4 Dec 2026, in place of About): `Zirc 0.1.5 (43)`, the version as
/// [`super::version_label`] says it, which an app follows with the stage's pill (`ALPHA`,
/// [`super::Words::stage`]) while there is one. The web chat has no version, so no line.
#[must_use]
pub fn settings_footer(version: &str, build: Option<&str>) -> String {
    format!(
        "{} {}",
        zirc_proto::NAME,
        super::version_label(version, build)
    )
}

/// The line under the person's name in Settings' header: their `handle` where it isn't
/// already the `name` shown, then the `office` shown, `henrik · Henrik's office`, as
/// `Henrik · Henrik's office` would say the name twice.
#[must_use]
pub fn settings_header_line(name: &str, handle: &str, office: &str) -> String {
    let handle = handle.trim();
    let handle =
        (!handle.is_empty() && !handle.eq_ignore_ascii_case(name.trim())).then_some(handle);
    handle
        .into_iter()
        .chain(Some(office.trim()).filter(|office| !office.is_empty()))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Settings' sections for `app`, in order, each that applies to it, `signed_in` to
/// zirc.dev or not, in the office called `org` (empty while it has no name).
#[must_use]
pub fn settings_sections(app: SettingsApp, signed_in: bool, org: &str) -> Vec<SettingsSection> {
    SettingsKind::ALL
        .into_iter()
        .filter(|kind| kind.applies(app, signed_in))
        .map(|kind| SettingsSection {
            kind,
            group: kind.group(),
            title: kind.title().to_owned(),
            id: format!("settings:{}", kind.id()),
            group_title: settings_group_title(kind.group(), app, org),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(app: SettingsApp, signed_in: bool) -> Vec<SettingsKind> {
        settings_sections(app, signed_in, "Henrik's office")
            .into_iter()
            .map(|section| section.kind)
            .collect()
    }

    #[test]
    fn every_app_lists_the_office_notifications_device_privacy_account_then_advanced() {
        use SettingsKind::*;
        // The Mac: the person, In <office>, Notifications, This Mac, Privacy, Your account,
        // Advanced (28 Nov 2026).
        assert_eq!(
            kinds(SettingsApp::Desktop, true),
            [
                Profile,
                Status,
                Mute,
                Sealed,
                Notifications,
                Agents,
                Appearance,
                Privacy,
                Organisations,
                Server
            ]
        );
        // The phones choose no server, their sign-in sets it, and have no zircd whose
        // sessions anyone may ask; they alone delete the account in the app.
        let phone = kinds(SettingsApp::Phone, true);
        assert_eq!(
            phone,
            [
                Profile,
                Status,
                Mute,
                Notifications,
                Appearance,
                Privacy,
                Organisations,
                DeleteAccount
            ]
        );
        assert!(!kinds(SettingsApp::Phone, false).contains(&DeleteAccount));
    }

    #[test]
    fn a_browser_and_a_mac_signed_out_list_less() {
        use SettingsKind::*;
        // A browser: the header, away and why, its key, how it looks, whom the person
        // blocks. No notifications, so nothing to mute or switch, and no version.
        assert_eq!(
            kinds(SettingsApp::Web, true),
            [Profile, Status, Sealed, Appearance, Privacy]
        );
        // Before signing in, nothing of zirc.dev's but signing in, with Offices.
        assert_eq!(
            kinds(SettingsApp::Desktop, false),
            [
                Sealed,
                Notifications,
                Agents,
                Appearance,
                Privacy,
                Organisations,
                Server
            ]
        );
        let groups: Vec<SettingsGroup> = settings_sections(SettingsApp::Desktop, true, "")
            .into_iter()
            .map(|section| section.group)
            .collect();
        assert!(groups.is_sorted_by_key(|group| *group as u8));
        let profile = &settings_sections(SettingsApp::Phone, true, "")[0];
        assert_eq!(
            (profile.group, profile.id.as_str()),
            (SettingsGroup::You, "settings:profile")
        );
    }

    #[test]
    fn groups_are_titled_in_office_words() {
        let titles = |app| -> Vec<String> {
            let mut titles: Vec<String> = settings_sections(app, true, "Henrik's office")
                .into_iter()
                .map(|section| section.group_title)
                .collect();
            titles.dedup();
            titles
        };
        assert_eq!(
            titles(SettingsApp::Phone),
            [
                "Profile",
                "In Henrik's office",
                "Notifications",
                "This phone",
                "Privacy",
                "Your account"
            ]
        );
        // Advanced is the Mac's alone, with its Server.
        assert_eq!(titles(SettingsApp::Desktop).last().unwrap(), ADVANCED_GROUP);
        assert!(!titles(SettingsApp::Web).contains(&ADVANCED_GROUP.to_owned()));
        assert_eq!(titles(SettingsApp::Desktop)[3], "This Mac");
        assert_eq!(titles(SettingsApp::Web)[2], "This browser");
        // Unnamed, as on the first run: words, never a blank heading.
        assert_eq!(
            settings_group_title(SettingsGroup::Office, SettingsApp::Desktop, " "),
            IN_THE_OFFICE
        );
    }

    #[test]
    fn deleting_says_which_organisations_are_left() {
        assert_eq!(
            deletion_words(&[]),
            "This deletes your account on zirc.dev and signs you out everywhere. Signing up \
             again with the same address makes a new account."
        );
        let words = deletion_words(&["Zirc".to_owned(), "Fjord".to_owned()]);
        assert!(words.contains("You leave Zirc, Fjord: "), "{words}");
        assert!(words.contains("on their servers are deleted"), "{words}");
    }

    #[test]
    fn deleting_is_confirmed_by_the_address_however_typed() {
        assert!(confirms_deletion(
            "henrik@zirc.example",
            " Henrik@Zirc.example "
        ));
        assert!(!confirms_deletion("", ""));
        assert!(!confirms_deletion("henrik@zirc.example", "henrik"));
        assert_eq!(
            type_to_confirm("henrik@zirc.example"),
            "Type henrik@zirc.example to confirm"
        );
    }

    #[test]
    fn the_foot_says_the_version() {
        assert_eq!(settings_footer("0.1.5", Some("43")), "Zirc 0.1.5 (43)");
        assert_eq!(settings_footer("0.1.5", None), "Zirc 0.1.5");
    }

    #[test]
    fn the_header_says_the_handle_only_where_the_name_doesnt() {
        assert_eq!(settings_header_line("mattias", "mattias", "Zirc"), "Zirc");
        assert_eq!(settings_header_line("Henrik", "henrik", ""), "");
        assert_eq!(
            settings_header_line("Henrik S", "henrik", "Zirc"),
            "henrik · Zirc"
        );
    }

    #[test]
    fn signing_out_and_looks() {
        assert_eq!(sign_out_of("Zirc"), "Sign out of Zirc…");
        // The system's, unless one is kept.
        assert!(theme_dark(None, true) && !theme_dark(Some("light"), true));
        assert!(theme_dark(Some("dark"), false) && theme_dark(Some("system"), true));
    }
}
