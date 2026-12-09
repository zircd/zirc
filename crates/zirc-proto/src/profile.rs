//! People's profiles at zirc.dev: the name and picture a person shows as. A person's zirc.dev
//! account holds one name and one picture, which every organisation they're in shows (the
//! user's choice, 20 Nov 2026), set on zirc.dev's account page alone. Where neither is set,
//! the name is their handle and the picture their initials.
//!
//! - `GET /api/me` answers the signed-in person's own [`Me`].
//! - `PATCH /api/me` with a [`NameChange`] sets the account's name.
//! - `POST /api/organisations/<slug>/handle` with a [`HandleChange`] changes the caller's own
//!   handle, their nick there.
//! - `GET /api/me/avatar?w=<width>` is the account's picture: 404 when there's none.
//! - `GET /api/profiles?nick=<nick>&nick=…` answers [`Profiles`]: how each nick, a person's
//!   or a machine's, shows in the caller's organisation.
//!
//! The picture is uploaded as [`crate::media`] says, [`crate::media::Purpose::AccountAvatar`]
//! (an app from before 20 Nov 2026 may send [`crate::media::Purpose::Avatar`], which zirc.dev
//! takes as the account's too), and authenticated as [`crate::media`]'s are.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the signed-in person's profile is, under the web app's address.
pub const ME_PATH: &str = "/api/me";

/// The signed-in person's account page, under the web app's address: where its name,
/// picture and handles are set, and it's deleted. Every app's Settings opens it from Profile.
pub const ACCOUNT_PAGE_PATH: &str = "/account";

/// The signed-in person's offices on the web app, under its address: where one is made or
/// joined. Web chat's Add organisation and Create or join one open it. `/orgs` until 29 Nov
/// 2026, which zirc.dev sends on here.
pub const ORGANISATIONS_PAGE_PATH: &str = "/offices";

/// Where an office's own pages are on the web app, under its address, each under the office's
/// slug: `/office/<slug>` is its Office, `/office/<slug>/coworkers` its Coworkers. Every path
/// to an office's page starts with it (`/orgs/<slug>` until 29 Nov 2026, which zirc.dev sends
/// on here). Two paths under it are `const`s of their own, as a `const` can't be built from
/// another: coworkers' `COWORKER_NAME_PATH` and zirc-chat's `HIRE_PAGE_PATH` copy it, and a
/// test each checks they stay under it.
pub const OFFICE_PAGE_PATH: &str = "/office";

/// The office `org`'s own page on the web app, by its slug, under its address: its Office.
#[must_use]
pub fn office_page_path(org: &str) -> String {
    format!("{OFFICE_PAGE_PATH}/{org}")
}

/// The office `org`'s own settings on the web app, by its slug, under its address: its name,
/// rooms, history and plan, which the web chat's Settings links to at its foot.
#[must_use]
pub fn office_settings_path(org: &str) -> String {
    format!("{}/server", office_page_path(org))
}

/// One of the pages zirc.dev alone has for an office, a flat list at its sidebar's foot (the
/// user's choice, 29 Nov 2026), which the apps open in the browser: its name, the mark drawn
/// before it and its address under the office's ([`office_page_path`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OfficePage {
    /// What tells it from the others: `insights`.
    pub id: &'static str,
    /// What it's called: `Insights`.
    pub title: &'static str,
    /// Its mark, by name, a line drawing each app draws: `chart`, `book`, `case`.
    pub icon: &'static str,
    /// Its address under the office's: `/insights`.
    pub path: &'static str,
}

/// The id of the office's page that connects its tools ([`OFFICE_PAGES`]), which what zirc's
/// own account tells of a tool links to.
pub const INTEGRATIONS: &str = "integrations";

/// The office's pages at its sidebar's foot, in order: Insights, Playbook, Desks and
/// Integrations. zirc.dev's sidebar and every app's list these.
pub const OFFICE_PAGES: [OfficePage; 4] = [
    OfficePage {
        id: "insights",
        title: "Insights",
        icon: "chart",
        path: "/insights",
    },
    OfficePage {
        id: "playbook",
        title: "Playbook",
        icon: "book",
        path: "/playbook",
    },
    // The office's desks, each a card saying what it does and what wakes it, where owners and
    // admins add and change them (the user's choices, 1 Dec 2026: the Coworkers board and the
    // Jobs page are one page, called and found as the sidebar's part is). Its id stays `jobs`;
    // zirc.dev sends `/jobs` and the Coworkers tab's old addresses here.
    OfficePage {
        id: "jobs",
        title: crate::coworkers::COWORKERS,
        icon: "case",
        path: "/desks",
    },
    // The tools connected to the office, a row each, and the desks each wakes (the user's
    // choices, 8 Dec 2026: "A: rows", in zirc.dev's main navigation with a link from each
    // app's office). Everyone reads it; owners and admins connect a tool and choose its desks.
    OfficePage {
        id: INTEGRATIONS,
        title: "Integrations",
        icon: "plug",
        path: "/integrations",
    },
];

/// The address of `page` of the office `org`, under the web app's.
#[must_use]
pub fn office_page_of(org: &str, page: &OfficePage) -> String {
    format!("{}{}", office_page_path(org), page.path)
}

/// Get started's own page under an office's ([`office_page_path`]), which its row atop the
/// sidebar opens: `/office/<slug>/start`.
#[must_use]
pub fn office_start_path(org: &str) -> String {
    format!("{}/start", office_page_path(org))
}

/// The office's People page, under an office's ([`office_page_path`]), which the People
/// heading opens: `/office/<slug>/people`.
#[must_use]
pub fn office_people_path(org: &str) -> String {
    format!("{}/people", office_page_path(org))
}

/// The People page's field that invites someone, under an office's ([`office_page_path`]),
/// which the People heading's plus opens: `/office/<slug>/people#invite`.
#[must_use]
pub fn office_invite_path(org: &str) -> String {
    format!("{}#{INVITE_ANCHOR}", office_people_path(org))
}

/// Where on the People page its field to invite is.
pub const INVITE_ANCHOR: &str = "invite";

/// Where the signed-in person's account picture is, under the web app's address.
pub const ME_AVATAR_PATH: &str = "/api/me/avatar";

/// Where profiles are looked up by nick, under the web app's address.
pub const PROFILES_PATH: &str = "/api/profiles";

/// The most characters a name has.
pub const NAME_MAX_CHARS: usize = 64;

/// The most bytes a name has, in UTF-8: Ergo's `realnamelen`, as it's sent as a real name.
pub const NAME_MAX_BYTES: usize = 150;

/// A name as a person gave it, trimmed, if it's one zirc takes: not empty, without control
/// characters, and within [`NAME_MAX_CHARS`] and [`NAME_MAX_BYTES`].
#[must_use]
pub fn name(text: &str) -> Option<&str> {
    let text = text.trim();
    let fits = !text.is_empty()
        && text.chars().count() <= NAME_MAX_CHARS
        && text.len() <= NAME_MAX_BYTES
        && !text.chars().any(char::is_control);
    fits.then_some(text)
}

/// The signed-in person, as their own Profile page shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Me {
    /// The address they sign in with.
    pub email: String,
    /// The account's name, `None` when they've set none.
    pub name: Option<String>,
    /// The account picture's version, `None` when there's none.
    pub avatar: Option<String>,
    /// Their organisations, with their handle in each.
    pub orgs: Vec<MeOrg>,
}

/// One of [`Me::orgs`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MeOrg {
    /// Its short name.
    pub slug: String,
    /// Its name.
    pub name: String,
    /// Their handle there.
    pub handle: String,
    /// Their role there. A member's from a zirc.dev older than roles, which says none.
    #[serde(default, with = "crate::role::lenient")]
    #[ts(as = "crate::role::Role")]
    pub role: crate::role::Role,
}

/// A change of the account's name: `None` clears it, so the handle shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NameChange {
    /// The new name.
    pub name: Option<String>,
}

/// A change of handle, the nick, in one organisation ([`crate::irc::handle_path`]). The
/// person's apps keep their passphrase and sign in as the new handle, those elsewhere once
/// the server refuses the old one ([`crate::login::PERSON_PATH`]); their machines follow by
/// themselves. The old nick is free for anyone to take, and what was said under it stays
/// under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HandleChange {
    /// The new handle: [`crate::names`]' rules; refused with 409 when anyone has it.
    pub handle: String,
}

/// How a nick shows in an organisation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Profile {
    /// The name to show: the account's, or the handle. A
    /// machine's is its owner's with the machine's: "Ada's mbp".
    pub name: String,
    /// The picture's version, `None` for initials. Draw it from
    /// [`crate::media::avatar_path`] with `?v=<version>`, so a new one isn't cached as the
    /// old.
    pub avatar: Option<String>,
}

/// [`PROFILES_PATH`]'s answer: each nick asked about that's someone in the organisation.
pub type Profiles = BTreeMap<String, Profile>;

/// The TypeScript declarations of these types, for [`crate::login::typescript`].
#[must_use]
pub(crate) fn typescript(config: &ts_rs::Config) -> Vec<String> {
    vec![
        Me::decl(config),
        MeOrg::decl(config),
        NameChange::decl(config),
        HandleChange::decl(config),
        Profile::decl(config),
        "type Profiles = { [nick in string]?: Profile };".to_owned(),
        format!("const INVITE_ANCHOR = {INVITE_ANCHOR:?};"),
        format!(
            "const OFFICE_PAGES: readonly {{ id: string; title: string; icon: \"chart\" | \"book\" | \"case\" | \"plug\"; path: string }}[] = {};",
            serde_json::to_string(&OFFICE_PAGES).expect("pages serialize")
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_office_page_is_under_the_office_page_path() {
        assert_eq!(office_page_path("acme"), "/office/acme");
        assert_eq!(office_settings_path("acme"), "/office/acme/server");
        assert_eq!(office_start_path("acme"), "/office/acme/start");
        assert_eq!(office_invite_path("acme"), "/office/acme/people#invite");
        for page in &OFFICE_PAGES {
            assert!(office_page_of("acme", page).starts_with(&office_page_path("acme")));
        }
        // The paths kept as constants elsewhere, as a const can't be built from another.
        let coworker = crate::coworkers::COWORKER_NAME_PATH.replace("{org}", "acme");
        assert!(
            coworker.starts_with(&office_page_path("acme")),
            "{coworker}"
        );
    }

    #[test]
    fn names_are_trimmed_and_kept_short() {
        assert_eq!(name("  Ada Lovelace "), Some("Ada Lovelace"));
        assert_eq!(name("   "), None);
        assert_eq!(name("a\u{7}b"), None);
        assert!(name(&"a".repeat(NAME_MAX_CHARS)).is_some());
        assert_eq!(name(&"a".repeat(NAME_MAX_CHARS + 1)), None);
        // 50 four-byte characters: few enough characters, too many bytes.
        assert_eq!(name(&"😀".repeat(50)), None);
    }

    #[test]
    fn a_cleared_name_is_null() {
        let change: NameChange = serde_json::from_str(r#"{"name":null}"#).unwrap();
        assert_eq!(change.name, None);
        let profile = Profile {
            name: "Ada".into(),
            avatar: None,
        };
        assert_eq!(
            serde_json::to_string(&profile).unwrap(),
            r#"{"name":"Ada","avatar":null}"#
        );
    }
}
