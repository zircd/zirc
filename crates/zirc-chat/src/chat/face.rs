//! Faces, as every app draws them beside a sidebar row, a message's head or a quote: a
//! person's photo or initials on their colour, an agent's tool or picture on its colour with
//! its owner's face small, or one of zirc's apps by its glyph. Everything a face needs is
//! here, so no app works out initials, colours or where a photo loads from.

use serde::Serialize;
use ts_rs::TS;

use zirc_proto::characters::Pose;

use super::conversation::Entry;
use super::{Avatar, Chat, nick_degrees};

impl Face {
    /// This face in `pose`: one drawn as a character, from that pose's still.
    #[must_use]
    pub fn posed(mut self, pose: Pose) -> Self {
        if let Self::Agent {
            character: Some(character),
            still,
            ..
        } = &mut self
        {
            *still = Some(zirc_proto::characters::still(character, pose));
        }
        self
    }
}

/// What an avatar shows, ready to draw: [`Avatar`] with its initials, colours and photos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(rename_all = "camelCase", tag = "kind")]
pub enum Face {
    /// A person: their photo, round, or their initials on their colour.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Person {
        /// Their nick, which a click on the face opens the card of.
        nick: String,
        /// Up to two letters, of the name they show as: `HS` for Henrik Sandberg.
        initials: String,
        /// Their colour, a hue in degrees from 0 up to 359, from their nick so it stays as
        /// names change ([`nick_degrees`]). Phones divide it by 360.
        hue: u16,
        /// Their photo's address, drawn in place of the initials: `None` for initials.
        photo: Option<String>,
    },
    /// An agent: its character, or the machine itself's tool's icon, on its colour, with its
    /// owner's face small at the bottom right.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Agent {
        /// The tool it runs in, such as `claude-code` ([`zirc_proto::CLAUDE_CODE`]), for its
        /// icon ([`super::tool_mark`]); `None` for a generic one.
        tool: Option<String>,
        /// Its colour, a hue in degrees, the same every time for the same session.
        hue: u16,
        /// Whose agent it is, by nick; empty for one that's nobody's, a role, which every app
        /// draws without its owner's small face.
        owner: String,
        /// The owner's initials, for the small face, as a person's.
        owner_initials: String,
        /// The owner's colour, a hue in degrees.
        owner_hue: u16,
        /// The owner's photo's address; `None` for their initials.
        owner_photo: Option<String>,
        /// The session's id, `cc-598aa1`; `None` for the machine itself and for a role.
        session: Option<String>,
        /// The hue its square is drawn on, decided here for every app: `hue` for a session
        /// that goes by a character of its own or a role; `None` for a session at a hot desk,
        /// its dealt character drawn on `hue` faded, mixed zirc-theme's `Character::at_no_desk` of
        /// the way toward the page's ground (the user's choice, 2 Dec 2026), and for the
        /// machine itself, on the muted ground.
        ground: Option<u16>,
        /// The character it's drawn as, one of [`zirc_proto::characters::CHARACTERS`] such as
        /// `char-07`: a coworker's, picked or dealt by its name, and a session's, its own or,
        /// at a hot desk, dealt by its id from those no coworker has. Every app draws that
        /// character's bust filling its square, edge to edge, on `ground`'s hue in
        /// zirc-theme's character ground (lighter, dimmed in dark mode), or on the muted one
        /// for none. `None` for the machine itself, drawn with its tool's icon.
        character: Option<String>,
        /// The still its character is drawn from, by what its files' names start with
        /// ([`zirc_proto::characters::still`]): `char-07`, or, where the face says how its desk
        /// stands, `char-07-working`, `-asked`, `-paused` or, nobody at the desk, `-empty`
        /// (the user's choices, 1 Dec 2026). A coworker's face says so everywhere but beside
        /// its messages, which are at rest ([`Chat::face_at_rest`]); a session at a hot desk's,
        /// in the Office. Every app draws `<still>-bust-…` and `<still>-full-…`, never working
        /// a name out from `character`. `None` with no character.
        still: Option<String>,
        /// A coworker's initials, `J` for John, which every app draws on its colour while its
        /// still is fetched or can't be (the user's choice, 1 Dec 2026: no app bundles a
        /// character, and a coworker shows its colour and initials until its picture comes).
        /// `None` for a session, which shows its tool's icon meanwhile.
        initials: Option<String>,
    },
    /// One of zirc's apps, CI or Alerts, or a machine's thread: a square with a glyph, never
    /// initials.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    App {
        /// What it draws, at most two letters: `CI`.
        glyph: String,
    },
}

/// Who a line is from, as its head shows them: [`super::Speaker`] with its face ready to
/// draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LineSpeaker {
    /// The avatar.
    pub face: Face,
    /// The name line, in bold: a person's name, an agent session's name, an app's name.
    pub name: String,
    /// What follows the name, muted: `mattias's agent` for an agent session.
    pub detail: Option<String>,
    /// What a screen reader says of them: `zirc-chat, mattias's Claude Code`.
    pub label: String,
    /// For an agent session, its id, `cc-598aa1`, whose card a click on them opens.
    pub session: Option<String>,
    /// Whether it's one of zirc's apps, CI or Alerts.
    pub app: bool,
    /// The tag after its name, decided here for every app, which draws it as it's given: none
    /// for anyone since a tool lost its APP tag (the user's choice, 1 Dec 2026: its picture and
    /// name say it's a tool). Goes once no app reads it.
    pub tag: Option<String>,
}

/// Where pictures load from: the web app and the organisation signed in to
/// ([`Chat::set_picture_site`]); and shared files, when not from the web app
/// ([`Chat::set_files_site`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct PictureSite {
    /// The web app, such as `https://zirc.dev`.
    pub(crate) web: Option<String>,
    /// The organisation's slug, such as `zirc`.
    pub(crate) org: Option<String>,
    /// Where the organisation's files are, when it isn't the web app: a self-hosted
    /// organisation's own server, such as `https://irc.zirc.com`.
    pub(crate) files: Option<String>,
}

impl Chat {
    /// Sets where pictures and files load from: the web app `web`, such as
    /// `https://zirc.dev`, and the organisation `org` signed in to, such as `zirc`. Until
    /// both are set, faces show initials; until `web` is, shared files show as notes, as
    /// nothing may be loaded from an address no one checked.
    pub fn set_picture_site(&mut self, web: Option<String>, org: Option<String>) {
        self.picture_site.web = web;
        self.picture_site.org = org;
    }

    /// Sets where the organisation's shared files are when it isn't the web app: a
    /// self-hosted organisation's own server, such as `https://irc.zirc.com`
    /// (`zirc_core::signin::SignIn::media`). Its files are drawn, and the web app's no
    /// longer are; people's pictures still load from the web app.
    pub fn set_files_site(&mut self, files: Option<String>) {
        self.picture_site.files = files;
    }

    /// The web app pictures load from, as [`Chat::set_picture_site`] set it.
    #[must_use]
    pub fn picture_web(&self) -> Option<&str> {
        self.picture_site.web.as_deref()
    }

    /// Where shared files are drawn from: the organisation's own server
    /// ([`Chat::set_files_site`]), or else the web app.
    #[must_use]
    pub fn files_web(&self) -> Option<&str> {
        self.picture_site
            .files
            .as_deref()
            .or(self.picture_site.web.as_deref())
    }

    /// `nick`'s photo's address, as every app loads it: the web app's member page for it,
    /// `<web>/m/<org>/@<nick>?v=<version>`, which the person's sign-in lets them see, with
    /// the version zirc-chat knows so a new one isn't cached as the old. Never the address
    /// the profile gives, which wants an app's credentials. `None` for initials, and while
    /// [`Chat::set_picture_site`] hasn't said where.
    #[must_use]
    pub fn photo(&self, nick: &str) -> Option<String> {
        let known = self.avatar_url(nick)?;
        let version = known
            .split_once('?')
            .and_then(|(_, query)| query.split('&').find_map(|pair| pair.strip_prefix("v=")))
            .unwrap_or_default();
        let web = self.picture_site.web.as_deref()?.trim_end_matches('/');
        let org = self.picture_site.org.as_deref()?;
        Some(format!("{web}/m/{org}/@{nick}?v={version}"))
    }

    /// `avatar` as every app draws it.
    #[must_use]
    pub fn face(&self, avatar: &Avatar) -> Face {
        match avatar {
            Avatar::Person { nick } if self.is_role(nick) => self.role_face(nick),
            Avatar::Person { nick } => Face::Person {
                nick: nick.clone(),
                initials: self.avatar_initials(nick),
                hue: nick_degrees(nick),
                photo: self.photo(nick),
            },
            Avatar::Agent {
                tool,
                hue,
                owner,
                session,
                picture,
            } => {
                // A character it goes by is its own, on its colour; else, at a hot desk, it's
                // dealt one, on no ground: every app draws it on its colour faded toward the
                // page's (the user's choices, 27 Nov 2026: a dealt character, drawn dimmer;
                // 2 Dec 2026: its colour, faded).
                let own = session
                    .as_deref()
                    .and_then(|session| self.agent_character(session, picture.as_deref()));
                let dealt = own.is_none().then(|| {
                    session
                        .as_deref()
                        .map(|session| self.hot_desk_character(session).to_owned())
                });
                let ground = own.as_ref().and(session.as_ref()).map(|_| *hue);
                let character = own.or(dealt.flatten());
                // A face drawn as a character carries no owner's small face in its corner, in
                // any app (the user's word, 29 Nov 2026: "remove" the small round picture of
                // its owner); whose it is is said in words beside it. Its hue stays, for the
                // ground of a hot desk's card.
                let badge = character.is_none();
                Face::Agent {
                    still: character.clone(),
                    initials: None,
                    tool: tool.clone(),
                    hue: *hue,
                    owner: if badge { owner.clone() } else { String::new() },
                    owner_initials: if badge {
                        self.avatar_initials(owner)
                    } else {
                        String::new()
                    },
                    owner_hue: nick_degrees(owner),
                    owner_photo: if badge { self.photo(owner) } else { None },
                    ground,
                    character,
                    session: session.clone(),
                }
            }
            Avatar::App { glyph, .. } => Face::App {
                glyph: glyph.clone(),
            },
        }
    }

    /// `avatar` as every app draws it where how a desk stands isn't the point, beside a message
    /// and in a quote: a coworker at rest, whatever its desk (the user's choice, 1 Dec 2026: "the
    /// picture beside each message keeps the idle face").
    #[must_use]
    pub fn face_at_rest(&self, avatar: &Avatar) -> Face {
        match avatar {
            Avatar::Person { nick } if self.is_role(nick) => self.role_face_in(nick, Pose::Idle),
            avatar => self.face(avatar),
        }
    }

    /// The coworker character the agent session `session` is drawn as, when the picture it
    /// goes by, in `chosen` or its latest message, is one.
    fn agent_character(&self, session: &str, chosen: Option<&str>) -> Option<String> {
        let chosen = chosen.or_else(|| self.session_pictures.get(session).map(String::as_str))?;
        zirc_proto::characters::character(chosen).map(str::to_owned)
    }

    /// A tool that posts, `label` its name in lower case (`sentry`, `ci`, zirc's own), as a
    /// card's head shows it when it's the tool that said it ("Cards are messages": Sentry,
    /// CI, Zirc and GitHub are senders by name): its picture as an app's, its name, no tag.
    #[must_use]
    pub fn tool_speaker(&self, label: &str) -> LineSpeaker {
        let avatar = Avatar::App {
            glyph: super::speaker::app_glyph(label),
            label: label.to_owned(),
        };
        let name = super::app_name(label);
        LineSpeaker {
            face: self.face_at_rest(&avatar),
            label: format!("{name}, app"),
            name,
            detail: None,
            session: None,
            app: true,
            tag: None,
        }
    }

    /// Who `entry` is from, as a line's head shows them ([`Chat::speaker`]): with the
    /// repository its line is about after the detail, `mattias's agent · api`, once `#agents`
    /// has heard more than one repository (the user's choice, 20 Nov 2026), so a team with
    /// one sees nothing new.
    #[must_use]
    pub fn line_speaker(&self, entry: &Entry) -> LineSpeaker {
        let speaker = self.speaker(entry);
        let session = match &speaker.avatar {
            Avatar::Agent { session, .. } => session.clone(),
            _ => None,
        };
        let several = self.presence.repositories(zirc_proto::AGENTS_CHANNEL) > 1;
        let (detail, label) = match entry.repo().filter(|_| several) {
            Some(repo) => (
                Some(match speaker.detail {
                    Some(detail) => format!("{detail} · {repo}"),
                    None => repo.to_owned(),
                }),
                format!("{}, in {repo}", speaker.label),
            ),
            None => (speaker.detail, speaker.label),
        };
        LineSpeaker {
            face: self.face_at_rest(&speaker.avatar),
            name: speaker.name,
            detail,
            label,
            session,
            app: speaker.is_app,
            // A coworker has no tag: its job follows its name, muted, as its detail (the
            // user's choice, 27 Nov 2026, in place of a ROLE tag); nor has a tool.
            tag: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{AGENTS_GLYPH, Options};

    /// A chat that knows Ada's profile, `Ada Lovelace` with a photo, and Bob's, without one.
    fn chat() -> Chat {
        let mut chat = Chat::new("me", "irc.zirc.test", Vec::new(), Options::default());
        let profiles: zirc_proto::profile::Profiles = serde_json::from_str(
            r#"{"ada": {"name": "Ada Lovelace", "avatar": "7"}, "bob": {"name": "Bob", "avatar": null}}"#,
        )
        .unwrap();
        chat.take_profiles(&profiles, "https://zirc.dev/");
        chat
    }

    fn person(nick: &str) -> Avatar {
        Avatar::Person { nick: nick.into() }
    }

    #[test]
    fn a_persons_initials_are_of_the_name_they_show_as() {
        let chat = chat();
        let Face::Person {
            nick,
            initials,
            hue,
            photo,
        } = chat.face(&person("ada"))
        else {
            panic!("a person's face");
        };
        assert_eq!(nick, "ada");
        assert_eq!(initials, "AL");
        assert_eq!(hue, nick_degrees("ada"));
        // No photo until the apps say where pictures load from.
        assert_eq!(photo, None);
        let Face::Person { initials, .. } = chat.face(&person("carol-ann")) else {
            panic!("a person's face");
        };
        assert_eq!(initials, "CA");
    }

    #[test]
    fn photos_load_from_the_web_apps_member_page() {
        let mut chat = chat();
        chat.set_picture_site(Some("https://zirc.dev/".into()), None);
        assert_eq!(chat.photo("ada"), None, "no organisation, no photo");
        chat.set_picture_site(Some("https://zirc.dev/".into()), Some("zirc".into()));
        assert_eq!(
            chat.photo("ada").as_deref(),
            Some("https://zirc.dev/m/zirc/@ada?v=7")
        );
        assert_eq!(chat.picture_web(), Some("https://zirc.dev/"));
        // Someone without a picture shows their initials.
        assert_eq!(chat.photo("bob"), None);
        assert_eq!(chat.photo("nobody"), None);
        let Face::Person { photo, .. } = chat.face(&person("ada")) else {
            panic!("a person's face");
        };
        assert_eq!(photo.as_deref(), Some("https://zirc.dev/m/zirc/@ada?v=7"));
    }

    #[test]
    fn an_agents_face_carries_its_owners() {
        let mut chat = chat();
        chat.set_picture_site(Some("https://zirc.dev".into()), Some("zirc".into()));
        let face = chat.face(&Avatar::Agent {
            tool: Some(zirc_proto::CLAUDE_CODE.into()),
            hue: 42,
            owner: "ada".into(),
            session: Some("cc-598aa1".into()),
            picture: Some("reviewer".into()),
        });
        assert_eq!(
            face,
            Face::Agent {
                tool: Some(zirc_proto::CLAUDE_CODE.into()),
                hue: 42,
                // Drawn as a character: no owner's small face.
                owner: String::new(),
                owner_initials: String::new(),
                owner_hue: nick_degrees("ada"),
                owner_photo: None,
                session: Some("cc-598aa1".into()),
                // At a hot desk: dealt a character, drawn on no colour.
                ground: None,
                character: Some(zirc_proto::characters::deal("cc-598aa1", []).into()),
                // At rest: only the Office says how a hot desk stands.
                still: Some(zirc_proto::characters::deal("cc-598aa1", []).into()),
                initials: None,
            }
        );
        // A session that goes by a coworker's character is drawn as it.
        let Face::Agent { character, .. } = chat.face(&Avatar::Agent {
            tool: None,
            hue: 60,
            owner: "ada".into(),
            session: Some("cc-c07".into()),
            picture: Some("char-07".into()),
        }) else {
            panic!("an agent's face");
        };
        assert_eq!(character.as_deref(), Some("char-07"));
        assert_eq!(
            chat.face(&Chat::agents_avatar()),
            Face::App {
                glyph: AGENTS_GLYPH.into()
            }
        );
    }

    #[test]
    fn faces_go_out_as_json_tagged_by_kind() {
        let face = chat().face(&person("bob"));
        let json = serde_json::to_value(&face).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "kind": "person",
                "nick": "bob",
                "initials": "B",
                "hue": nick_degrees("bob"),
                "photo": null,
            })
        );
        let agent = Face::Agent {
            tool: None,
            hue: 1,
            owner: "bob".into(),
            owner_initials: "B".into(),
            owner_hue: 2,
            owner_photo: None,
            session: None,
            ground: None,
            character: None,
            still: None,
            initials: None,
        };
        let json = serde_json::to_value(&agent).unwrap();
        assert_eq!(json["kind"], "agent");
        assert_eq!(json["ownerInitials"], "B");
        assert_eq!(json["ownerHue"], 2);
    }
}
