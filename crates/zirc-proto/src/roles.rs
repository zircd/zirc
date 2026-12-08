//! Roles: an office's coworkers as readers from before coworkers (27 Nov 2026) read them, a
//! zircd, an app or zirc.dev's own pages released then. A role is a coworker that has a
//! repository, named by its nick and doing what its job says ([`crate::coworkers::Staff::roles`]):
//! its definition ([`Definition`]), the office's whole listing ([`Listing`], with the addresses
//! tools post to, [`Address`]) and how each desk stands ([`Standing`]), which the server's
//! sidecar answers at [`ACCOUNTS_PATH`].
//!
//! The desk itself, who sits there, what wakes them and what they say as the coworker, is
//! [`crate::desk`]'s.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use std::collections::BTreeMap;

use crate::desk::Seat;
use crate::inbound::Tool;
use crate::trigger::Trigger;

/// The seats a role has: one, until one proves too few (crews wait).
pub const SEATS: u8 = 1;

/// The longest a role's brief is, in characters: room for how a job is done here, as the
/// fixer's carries what the four workflows it replaced said.
pub const MAX_BRIEF: usize = 8000;

/// Where zirc.dev gives a server its organisation's roles, whole ([`Listing`], `PUT`), and
/// reads how they stand ([`Standing`], `GET`), on the sidecar's accounts API, which only
/// zirc.dev reaches.
pub const ACCOUNTS_PATH: &str = "/v1/roles";

/// Where a tool posts to a role, at its organisation's server's own host
/// (`https://<slug>.irc.zirc.dev/in/fixer/<secret>`), so what it posts never passes zirc.dev:
/// the role's name, then the secret only its admins see. zirc.dev makes the secret, and gives
/// the server only its digest ([`Address`]).
pub const INBOUND_PATH: &str = "/in/{role}/{secret}";

/// The role an office's own address is for ([`INBOUND_PATH`],
/// `https://<slug>.irc.zirc.dev/in/_office/<secret>`): a tool is connected to the office
/// once, there, and what it reports wakes whichever desk takes that kind (the user's choice,
/// 8 Dec 2026). No desk or job can be named so: a name starts with a letter.
pub const OFFICE_ROLE: &str = "_office";

/// The most triggers a role has.
pub const MAX_TRIGGERS: usize = 16;

/// The most roles an organisation has.
pub const MAX_ROLES: usize = 32;

/// A role as an organisation's admins define it on zirc.dev.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "RoleDefinition")]
pub struct Definition {
    /// Its name, which is its nick on the server: unique in the organisation ([`check_name`]),
    /// such as `fixer`.
    pub name: String,
    /// For a coworker's desk, the name the coworker is shown by
    /// ([`crate::coworkers::Coworker::shown_name`]): `John`. None for a role of before, shown
    /// by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shown_name: Option<String>,
    /// The repository its seat is taken from a checkout of, by name as zirc spells it
    /// ([`crate::Message::repo`]), such as `monorepo`.
    pub repository: String,
    /// What it does, given to whoever takes it, as zirc.dev's "What it does" says.
    pub brief: String,
    /// What wakes its holder, besides a direct message, which always does. A trigger this
    /// reader can't read, as a newer zirc.dev may say, is left out ([`crate::lenient`]).
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Vec<Trigger>")]
    #[schemars(with = "Vec<Trigger>")]
    pub triggers: Vec<Trigger>,
    /// How many seats it has: [`SEATS`].
    #[serde(default = "one_seat")]
    pub seats: u8,
    /// The kinds of report it takes ([`crate::job_report::Subject`]), as its admins chose
    /// them on zirc.dev's Roles tab. A kind this reader doesn't know is left out
    /// ([`crate::lenient`]), as it couldn't take one.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::lenient::known_ones"
    )]
    #[ts(as = "Vec<crate::job_report::Subject>")]
    #[schemars(with = "Vec<crate::job_report::Subject>")]
    pub reports: Vec<crate::job_report::Subject>,
    /// The picture its admins picked for it, one of [`crate::characters::CHARACTERS`] or [`crate::AGENT_AVATARS`]; without one,
    /// the one its name tells ([`Definition::picture`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picture: Option<String>,
    /// The colour its admins picked for it, a hue in degrees under 360, one of [`HUES`] as
    /// zirc.dev offers them; without one, its name's, as every nick's is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hue: Option<u16>,
}

/// The colours a role's admins pick from, each a hue in degrees with what a screen reader
/// calls it, in the order zirc.dev's picker offers them.
pub const HUES: [(u16, &str); 12] = [
    (0, "red"),
    (30, "orange"),
    (60, "yellow"),
    (90, "lime"),
    (120, "green"),
    (150, "mint"),
    (180, "teal"),
    (210, "azure"),
    (240, "blue"),
    (270, "violet"),
    (300, "magenta"),
    (330, "rose"),
];

/// The METADATA key a role's server says its [`Look`] under, on the role's nick, for apps
/// to draw it as its admins picked: deleted while they've picked nothing.
pub const LOOK_KEY: &str = "zirc.dev/role-look";

/// What a role's admins picked of how it looks: what its server says under [`LOOK_KEY`],
/// as JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// Its picture, if one's picked ([`Definition::picture`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// Its colour, if one's picked ([`Definition::hue`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
}

impl Look {
    /// It as its server says it, or `None` when nothing's picked, which deletes the key.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        (self != &Self::default()).then(|| serde_json::to_string(self).unwrap_or_default())
    }

    /// What `said` under [`LOOK_KEY`] picks: nothing where it doesn't read, or picks what
    /// this reader can't draw.
    #[must_use]
    pub fn of(said: &str) -> Self {
        let look: Self = serde_json::from_str(said).unwrap_or_default();
        Self {
            picture: look
                .picture
                .filter(|picture| crate::characters::is_picture(picture)),
            hue: look.hue.filter(|hue| *hue < 360),
        }
    }

    /// The picture a role named `role` is drawn with: the one picked, else the one its name
    /// tells ([`crate::agent_picture`]).
    #[must_use]
    pub fn picture_of(&self, role: &str) -> &str {
        self.picture
            .as_deref()
            .unwrap_or_else(|| crate::agent_picture(Some(role), Some(role)))
    }
}

fn one_seat() -> u8 {
    SEATS
}

/// An organisation's roles, as zirc.dev syncs them to its server: whole each time, with a
/// version that changes whenever they do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "RoleListing")]
pub struct Listing {
    /// Every role, in the order zirc.dev lists them.
    pub roles: Vec<Definition>,
    /// Each role's webhook address, as the server knows it: by its secret's digest alone.
    /// The server never says them back ([`Listing::without_addresses`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<Address>,
    /// What they're at: anything that changes when they do, a new secret too.
    pub version: String,
}

/// The tools that sign what they post with a secret of their own, which a role's admins paste
/// on zirc.dev ([`Address::signing`]). GitHub signs with the address's own secret, and any
/// other tool with nothing.
pub const SIGNED_BY_OWN: [Tool; 3] = [Tool::Sentry, Tool::Linear, Tool::Pagerduty];

/// The most characters a tool's signing secret has.
pub const SIGNING_MAX: usize = 128;

/// A role's webhook address ([`INBOUND_PATH`]) as its server is given it: the SHA-256 of its
/// secret, in lowercase hex, never the secret, which zirc.dev keeps for the role's admins. A
/// new secret (Rotate, on zirc.dev) is a new listing, which the server takes at once, and the
/// old one opens nothing from then on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "RoleAddress")]
pub struct Address {
    /// The role's name.
    pub role: String,
    /// The SHA-256 of its secret, in hex ([`Address::digest_of`]).
    pub digest: String,
    /// The secret each tool of [`SIGNED_BY_OWN`] signs its posts with, as the tool gave it to
    /// the role's admins: the server checks those posts' signatures with it, and takes no
    /// unsigned or wrongly signed post from that tool. Never said back
    /// ([`Listing::without_addresses`]). A tool this reader doesn't know is left out.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "crate::lenient::known_keys"
    )]
    #[ts(type = "Partial<Record<InboundTool, string>>")]
    #[schemars(with = "BTreeMap<Tool, String>")]
    pub signing: BTreeMap<Tool, String>,
}

impl Address {
    /// The rules it keeps: signing secrets only for the tools that sign with their own, each
    /// some characters on a line, [`SIGNING_MAX`] at most.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for the admin.
    pub fn check(&self) -> Result<(), String> {
        for (tool, secret) in &self.signing {
            if !SIGNED_BY_OWN.contains(tool) {
                return Err(format!(
                    "{} doesn't sign with a secret of its own",
                    tool.name()
                ));
            }
            if secret.is_empty()
                || secret.chars().count() > SIGNING_MAX
                || secret.chars().any(char::is_control)
            {
                return Err(format!(
                    "{}'s signing secret is 1 to {SIGNING_MAX} characters on a line",
                    tool.name()
                ));
            }
        }
        Ok(())
    }

    /// The secret `tool` signs its posts to this address with, where its admins gave one.
    #[must_use]
    pub fn signing_secret(&self, tool: Tool) -> Option<&str> {
        self.signing.get(&tool).map(String::as_str)
    }

    /// The digest a secret is given as.
    #[must_use]
    pub fn digest_of(secret: &str) -> String {
        use sha2::{Digest as _, Sha256};
        crate::hex(&Sha256::digest(secret.as_bytes()))
    }

    /// Whether `secret` is this address's, compared in time that doesn't say how much of it
    /// matched.
    #[must_use]
    pub fn opens(&self, secret: &str) -> bool {
        let given = Self::digest_of(secret);
        given.len() == self.digest.len()
            && given
                .bytes()
                .zip(self.digest.bytes())
                .fold(0u8, |differ, (a, b)| differ | (a ^ b))
                == 0
    }
}

impl Listing {
    /// The role named `name`, if there's one.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<&Definition> {
        self.roles.iter().find(|role| role.name == name)
    }

    /// Whether `secret` opens the address of the role named `role`.
    #[must_use]
    pub fn opens(&self, role: &str, secret: &str) -> bool {
        self.addresses
            .iter()
            .any(|address| address.role == role && address.opens(secret))
    }

    /// The listing without its addresses, as the server says it back to anyone.
    #[must_use]
    pub fn without_addresses(mut self) -> Self {
        self.addresses.clear();
        self
    }

    /// The rules the listing keeps: each role's, at most [`MAX_ROLES`], no name twice.
    ///
    /// # Errors
    ///
    /// What's wrong, naming the role.
    pub fn check(&self) -> Result<(), String> {
        if self.roles.len() > MAX_ROLES {
            return Err(format!("an organisation has at most {MAX_ROLES} roles"));
        }
        let mut names = std::collections::BTreeSet::new();
        for role in &self.roles {
            role.check()
                .map_err(|why| format!("{}: {why}", role.name))?;
            if !names.insert(role.name.as_str()) {
                return Err(format!(
                    "{} is named twice: a role's name is unique",
                    role.name
                ));
            }
        }
        for address in &self.addresses {
            address
                .check()
                .map_err(|why| format!("{}: {why}", address.role))?;
        }
        Ok(())
    }
}

/// Where the server's content API answers how its roles stand ([`Standing`]), under its
/// `/api/v1`: for the organisation's people and their machines, and zirc.dev's Roles tab.
pub const PATH: &str = "/roles";

/// How an organisation's roles stand, as its server answers at [`PATH`]: each role, and its
/// seat, in the listing's order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "RoleStanding")]
pub struct Standing {
    /// The roles, as zirc.dev last synced them.
    pub listing: Listing,
    /// Each role's seat, in the same order.
    pub seats: Vec<Seat>,
    /// The coworkers and jobs the roles are ([`crate::coworkers`]), each coworker's repository
    /// as the server knows it: the listing is every coworker as a role
    /// ([`crate::coworkers::Staff::desks`]). Empty from a server older than it.
    #[serde(default)]
    pub staff: crate::coworkers::Staff,
}

/// A role's seat as zirc.dev's Roles tab draws it, filled by the server as the apps fill
/// theirs (zirc-chat's `role_face` and `holder_machine`), so the dashboard draws the same
/// face, colour and machine without a rule of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(optional_fields, rename = "RoleSeatShown")]
pub struct SeatShown {
    /// The seat.
    #[serde(flatten)]
    pub seat: Seat,
    /// Its character, one of [`crate::characters::CHARACTERS`], as every app draws it
    /// ([`crate::characters::of_coworkers`]).
    pub picture: String,
    /// Its colour, a hue in degrees, as every app colours its nick.
    pub hue: u16,
    /// The holder's machine as people read it: `Henrik's mbp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder_machine: Option<String>,
    /// The last holder's machine, the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_machine: Option<String>,
    /// Whose session sits there and its tool, as the apps' Unnamed rows say it: `Henrik's
    /// Claude Code` (zirc-rules' `whose_tool`, capitalised); none while it's empty or its
    /// machine's owner isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sitting: Option<String>,
    /// Its day in words ([`Seat::day`]).
    pub day: String,
    /// Who holds it, as a member row's second line says ([`Seat::member_line`]): `main-fix ·
    /// Henrik's mbp`, or `Empty · 1 waiting`. Empty from a server older than it.
    #[serde(default)]
    pub held: String,
}

/// How an organisation's roles stand, as its server answers zirc.dev at [`ACCOUNTS_PATH`]:
/// [`Standing`] with each seat as the Roles tab draws it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[ts(rename = "RoleStandingShown")]
pub struct StandingShown {
    /// The roles, as zirc.dev last synced them.
    pub listing: Listing,
    /// Each role's seat, in the same order.
    pub seats: Vec<SeatShown>,
    /// The coworkers and jobs the roles are ([`Standing::staff`]).
    #[serde(default)]
    pub staff: crate::coworkers::Staff,
    /// When the server last heard each of [`crate::job_report::Subject::reporters`], for
    /// every role that takes its kinds. Empty from a server older than it.
    #[serde(default)]
    pub reporters: Vec<crate::inbound::HeardReporter>,
    /// Every signal the office's desks may wake on, with the desks on each
    /// ([`crate::signals::of`]): what Add a desk and a desk's page list. Empty from a server
    /// older than it.
    #[serde(default)]
    pub signals: Vec<crate::signals::Signal>,
}

impl Standing {
    /// Role `name` and its seat, if there's one.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<(&Definition, Option<&Seat>)> {
        let role = self.listing.role(name)?;
        Some((role, self.seats.iter().find(|seat| seat.role == name)))
    }
}

impl Definition {
    /// The name it's shown by: a coworker's (`John`), else its own.
    #[must_use]
    pub fn shown(&self) -> &str {
        self.shown_name.as_deref().unwrap_or(&self.name)
    }

    /// The rules a role keeps that need nothing but itself.
    ///
    /// # Errors
    ///
    /// What's wrong, in words for the admin who wrote it.
    pub fn check(&self) -> Result<(), String> {
        if let Some(why) = crate::names::role_problem(&self.name) {
            return Err(why);
        }
        if self.repository.trim().is_empty() {
            return Err("a role has a repository its seat is taken in".to_owned());
        }
        if self.brief.trim().is_empty() || self.brief.chars().count() > MAX_BRIEF {
            return Err(format!(
                "what a role does is some words, {MAX_BRIEF} characters at most"
            ));
        }
        if self.seats != SEATS {
            return Err(format!("a role has {SEATS} seat"));
        }
        if self.triggers.len() > MAX_TRIGGERS {
            return Err(format!("a role wakes on at most {MAX_TRIGGERS} things"));
        }
        for trigger in &self.triggers {
            trigger.check()?;
        }
        if let Some(picture) = &self.picture
            && !crate::characters::is_picture(picture)
        {
            return Err(format!("{picture} isn't a picture a role can have"));
        }
        if self.hue.is_some_and(|hue| hue >= 360) {
            return Err("a role's colour is a hue under 360 degrees".to_owned());
        }
        Ok(())
    }

    /// What its admins picked of how it looks.
    #[must_use]
    pub fn look(&self) -> Look {
        Look {
            picture: self.picture.clone(),
            hue: self.hue,
        }
    }

    /// What wakes it, as people read it after "Wakes on": its triggers', then a direct
    /// message, which always does.
    #[must_use]
    pub fn wakes_on(&self) -> Vec<String> {
        self.triggers
            .iter()
            .map(Trigger::words)
            .chain([WAKES_ON_MESSAGE.to_owned()])
            .collect()
    }
}

/// What every role wakes on, as [`Definition::wakes_on`] ends.
pub const WAKES_ON_MESSAGE: &str = "a direct message";

/// The TypeScript the web app reads roles as.
#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    crate::trigger::typescript(config)
        .into_iter()
        .chain([
            Definition::decl(config),
            Listing::decl(config),
            Address::decl(config),
            crate::desk::Holder::decl(config),
            crate::desk::Seat::decl(config),
            crate::desk::Vacant::decl(config),
            crate::desk::SeatChange::decl(config),
            Standing::decl(config),
            SeatShown::decl(config),
            StandingShown::decl(config),
            format!("const ROLE_SEATS = {SEATS};"),
            format!(
                "const ROLE_HUES: readonly {{ hue: number; name: string }}[] = [{}];",
                HUES.map(|(hue, name)| format!("{{ hue: {hue}, name: {name:?} }}"))
                    .join(", ")
            ),
            format!("const ROLE_MAX_BRIEF = {MAX_BRIEF};"),
            format!("const TAKE_COMMAND = {:?};", crate::desk::TAKE_COMMAND),
            format!("const ROLES_ACCOUNTS_PATH = {ACCOUNTS_PATH:?};"),
            format!("const INBOUND_PATH = {INBOUND_PATH:?};"),
            format!("const OFFICE_ROLE = {OFFICE_ROLE:?};"),
            format!(
                "const SIGNED_BY_OWN: readonly InboundTool[] = [{}];",
                SIGNED_BY_OWN
                    .iter()
                    .map(|tool| format!("{:?}", tool.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            format!("const SIGNING_MAX = {SIGNING_MAX};"),
        ])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_has_the_picture_and_colour_picked_or_its_names() {
        let mut role = fixer();
        assert_eq!(role.look().said(), None);
        assert_eq!(role.look().picture_of("fixer"), "fixer");
        assert!(!serde_json::to_string(&role).unwrap().contains("picture"));
        role.picture = Some("designer".into());
        role.hue = Some(210);
        role.check().unwrap();
        let said = role.look().said().unwrap();
        assert_eq!(said, r#"{"picture":"designer","hue":210}"#);
        assert_eq!(Look::of(&said), role.look());
        assert_eq!(role.look().picture_of("fixer"), "designer");
        // What a newer server may say and this reader can't draw is nothing picked.
        assert_eq!(
            Look::of(r#"{"picture":"hologram","hue":400}"#),
            Look::default()
        );
        role.picture = Some("hologram".into());
        assert!(role.check().unwrap_err().contains("hologram"));
        // Every colour offered is one a role can have.
        role.picture = None;
        for (hue, _) in HUES {
            role.hue = Some(hue);
            role.check().unwrap();
        }
        role.hue = Some(360);
        assert!(role.check().is_err());
    }

    fn fixer() -> Definition {
        serde_json::from_value(serde_json::json!({
            "name": "fixer",
            "repository": "monorepo",
            "brief": "Owns a broken master and flaky tests.",
            "triggers": [{"state": "master", "level": "broken"}],
        }))
        .unwrap()
    }

    #[test]
    fn a_definition_has_one_seat_and_wakes_on_a_message_too() {
        let role = fixer();
        assert_eq!(role.seats, 1);
        assert_eq!(role.check(), Ok(()));
        assert_eq!(
            role.wakes_on(),
            ["the default branch is broken", "a direct message"]
        );
        let listing = Listing {
            roles: vec![role.clone(), role],
            addresses: vec![],
            version: "1".into(),
        };
        assert!(listing.check().unwrap_err().contains("named twice"));
    }

    #[test]
    fn an_address_opens_with_its_secret_alone() {
        let secret = "k7Qp2vXe9LmR0aBcDeFgHiJk";
        let listing = Listing {
            roles: vec![fixer()],
            addresses: vec![Address {
                role: "fixer".into(),
                digest: Address::digest_of(secret),
                signing: BTreeMap::new(),
            }],
            version: "1".into(),
        };
        assert_eq!(
            Address::digest_of("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(listing.opens("fixer", secret));
        assert!(!listing.opens("fixer", "k7Qp2vXe9LmR0aBcDeFgHiJ"));
        assert!(!listing.opens("triage", secret));
        assert!(!listing.clone().without_addresses().opens("fixer", secret));
        let said = serde_json::to_value(listing.without_addresses()).unwrap();
        assert!(said.get("addresses").is_none());
        assert_eq!(
            INBOUND_PATH
                .replace("{role}", "fixer")
                .replace("{secret}", secret),
            format!("/in/fixer/{secret}")
        );
    }

    #[test]
    fn a_tool_signs_with_a_secret_of_its_own_only_where_it_has_one() {
        let address = |tool, secret: &str| Listing {
            roles: vec![fixer()],
            addresses: vec![Address {
                role: "fixer".into(),
                digest: Address::digest_of("k7Qp2vXe9LmR0aBcDeFgHiJk"),
                signing: BTreeMap::from([(tool, secret.to_owned())]),
            }],
            version: "1".into(),
        };
        let linear = address(Tool::Linear, "lin_wh_abc");
        assert_eq!(linear.check(), Ok(()));
        assert_eq!(
            linear.addresses[0].signing_secret(Tool::Linear),
            Some("lin_wh_abc")
        );
        assert_eq!(linear.addresses[0].signing_secret(Tool::Sentry), None);
        assert!(
            address(Tool::Github, "x")
                .check()
                .unwrap_err()
                .contains("GitHub doesn't sign with a secret of its own")
        );
        assert!(address(Tool::Sentry, "").check().is_err());
        assert!(address(Tool::Sentry, "a\nb").check().is_err());
        assert!(
            address(Tool::Pagerduty, &"x".repeat(SIGNING_MAX + 1))
                .check()
                .is_err()
        );
        let said = serde_json::to_value(linear.without_addresses()).unwrap();
        assert!(said.get("addresses").is_none());
    }

    #[test]
    fn names_are_shaped_as_handles_and_not_zircs() {
        let problem = crate::names::role_problem;
        assert_eq!(problem("fixer"), None);
        assert_eq!(problem("web_fixer"), None);
        assert!(problem("Fixer").is_some());
        assert!(problem("f").is_some());
        assert!(problem("zirc").is_some());
        let mut role = fixer();
        role.seats = 2;
        assert!(role.check().is_err());
    }

    /// The roles as a server answered `zirc coworkers` on 26 Nov 2026 (GET /api/v1/roles, its
    /// seats as the Roles tab draws them), which zirc 0.1.67 couldn't read: its holder's card
    /// had no title, which 40d9584 made optional.
    fn answered_today() -> serde_json::Value {
        serde_json::json!({
            "listing": {
                "roles": [{
                    "name": "fixer",
                    "repository": "monorepo",
                    "brief": "Owns a broken master and flaky tests.",
                    "triggers": [
                        {"state": "master", "level": "broken"},
                        {"landed": ["MODULE.bazel"]},
                        {"every": "7d", "day": "mon", "at": "09:00"},
                    ],
                    "seats": 1,
                    "reports": ["warning", "flaky", "container"],
                }, {
                    "name": "oncall",
                    "repository": "server",
                    "brief": "Owns errors in production.",
                    "reports": ["error", "issue", "incident"],
                }],
                "version": "v7",
            },
            "seats": [{
                "role": "fixer",
                "repository": "monorepo",
                "holder": {"machine": "mattias-mbp", "since": 1_764_000_000_000_u64,
                           "session": "cc-8acfe2", "name": "fixer", "tool": "claude-code"},
                "last": {"machine": "mattias-mbp", "since": 1, "session": "cc-1",
                         "title": "Fix master"},
                "waiting": 2,
                "wakes_on": ["the default branch is broken", "a direct message"],
                "woke_today": 3,
                "picture": "fixer",
                "hue": 210,
                "holder_machine": "Mattias's mbp",
                "day": "Woke 3 times today · 2 messages waiting",
            }, {
                "role": "oncall",
                "repository": "server",
                "wakes_on": ["a direct message"],
                "picture": "oncall",
                "hue": 30,
                "day": "Not woken today",
            }],
        })
    }

    #[test]
    fn todays_listing_reads() {
        let standing: Standing = serde_json::from_value(answered_today()).unwrap();
        let (fixer, seat) = standing.role("fixer").unwrap();
        assert_eq!(fixer.triggers.len(), 3);
        let holder = seat.unwrap().holder.as_ref().unwrap();
        assert_eq!(
            (holder.session.title.as_deref(), holder.machine.as_str()),
            (None, "mattias-mbp")
        );
        let last = seat.unwrap().last.as_ref().unwrap();
        assert_eq!(last.session.title.as_deref(), Some("Fix master"));
        let (oncall, _) = standing.role("oncall").unwrap();
        assert_eq!(oncall.reports, crate::job_report::Subject::ALL[3..6]);
        // And what zirc.dev is answered, the same.
        let shown: StandingShown = serde_json::from_value(answered_today()).unwrap();
        assert_eq!(
            shown.seats[0].holder_machine.as_deref(),
            Some("Mattias's mbp")
        );
    }

    #[test]
    fn a_newer_servers_listing_still_reads() {
        let mut said = answered_today();
        let fixer = &mut said["listing"]["roles"][0];
        // A kind of report, a kind of trigger and a level this reader doesn't know, and
        // fields it doesn't know, all over.
        fixer["reports"] = serde_json::json!(["warning", "deploy", "flaky"]);
        fixer["triggers"] = serde_json::json!([
            {"state": "master", "level": "broken"},
            {"state": "master", "level": "on-fire"},
            {"cron": "0 9 * * 1"},
            {"landed": ["web"], "only_on": "master"},
        ]);
        fixer["colour"] = serde_json::json!("teal");
        said["listing"]["addresses"] = serde_json::json!([{
            "role": "fixer", "digest": "ab", "signing": {"sentry": "s", "bugsnag": "b"},
            "rotated": 3,
        }]);
        said["seats"][0]["holder"]["avatar"] = serde_json::json!("gem");
        said["seats"][0]["mood"] = serde_json::json!({"calm": true});
        said["generation"] = serde_json::json!(2);
        let standing: Standing = serde_json::from_value(said).unwrap();
        let (fixer, seat) = standing.role("fixer").unwrap();
        assert_eq!(
            fixer.reports,
            [
                crate::job_report::Subject::Warning,
                crate::job_report::Subject::Flaky
            ]
        );
        assert_eq!(
            fixer.wakes_on(),
            ["the default branch is broken", WAKES_ON_MESSAGE]
        );
        assert_eq!(
            standing.listing.addresses[0]
                .signing
                .keys()
                .collect::<Vec<_>>(),
            [&Tool::Sentry]
        );
        // What it wakes on is the server's words, which name what this reader can't.
        assert_eq!(
            seat.unwrap().wakes_on,
            ["the default branch is broken", "a direct message"]
        );
        assert_eq!(
            seat.unwrap().holder.as_ref().unwrap().session.session,
            "cc-8acfe2"
        );
    }
}
