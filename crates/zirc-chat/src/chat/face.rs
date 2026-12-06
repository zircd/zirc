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
    /// An agent: a role's character, or a session's or the machine's tool's icon, on its colour;
    /// the machine itself with its owner's face small at the bottom right.
    #[serde(rename_all = "camelCase")]
    #[ts(rename_all = "camelCase")]
    Agent {
        /// The tool it runs in, such as `claude-code` ([`zirc_proto::CLAUDE_CODE`]), for its
        /// icon ([`super::tool_mark`]); `None` for a generic one.
        tool: Option<String>,
        /// Its colour, a hue in degrees, the same every time for the same session.
        hue: u16,
        /// Whose agent it is, by nick, for the machine itself; empty for a session and a role,
        /// which every app draws without its owner's small face.
        owner: String,
        /// The owner's initials, for the small face, as a person's.
        owner_initials: String,
        /// The owner's colour, a hue in degrees.
        owner_hue: u16,
        /// The owner's photo's address; `None` for their initials.
        owner_photo: Option<String>,
        /// The session's id, `cc-598aa1`; `None` for the machine itself and for a role.
        session: Option<String>,
        /// The hue its square is drawn on, decided here for every app: `hue` for a session at
        /// no desk, its tool's mark on its colour (the user's choice, 4 Dec 2026), and for a
        /// role, its character on its colour; `None` for the machine itself, on the muted
        /// ground.
        ground: Option<u16>,
        /// The character it's drawn as, one of [`zirc_proto::characters::CHARACTERS`] such as
        /// `char-07`: a coworker's, picked or dealt by its name; faces stay on desks. Every app
        /// draws that character's bust filling its square, edge to edge, on `ground`'s hue in
        /// zirc-theme's character ground (lighter, dimmed in dark mode). `None` for a session
        /// at no desk and the machine itself, drawn with its tool's icon.
        character: Option<String>,
        /// The still its character is drawn from, by what its files' names start with
        /// ([`zirc_proto::characters::still`]): `char-07`, or, where the face says how its desk
        /// stands, `char-07-working`, `-asked` or, nobody at the desk, `-empty`
        /// (the user's choices, 1 Dec 2026). A coworker's face says so everywhere but beside
        /// its messages, which are at rest ([`Chat::face_at_rest`]). Every app draws `<still>-bust-…` and `<still>-full-…`, never working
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
    /// Whether it's an agent session that has ended ([`super::Speaker::gone`]): every app
    /// draws its name dimmed, in its muted text role.
    pub gone: bool,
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
            } => {
                // A session at no desk is its tool's mark on its own colour, never a character:
                // faces stay on desks (the user's choice, 4 Dec 2026), and a seated session is
                // drawn as its desk ([`Chat::session_face`]). Whose it is is said in words beside
                // it, so only the machine itself, no session's, carries its owner's small face.
                let machine = session.is_none();
                Face::Agent {
                    still: None,
                    initials: None,
                    tool: tool.clone(),
                    hue: *hue,
                    owner: if machine {
                        owner.clone()
                    } else {
                        String::new()
                    },
                    owner_initials: if machine {
                        self.avatar_initials(owner)
                    } else {
                        String::new()
                    },
                    owner_hue: nick_degrees(owner),
                    owner_photo: if machine { self.photo(owner) } else { None },
                    ground: session.as_ref().map(|_| *hue),
                    character: None,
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
            gone: false,
        }
    }

    /// Who `entry` is from, as a line's head shows them ([`Chat::speaker`]): with the
    /// repository its line is about after the detail, `mattias's agent · api`, once `#agents`
    /// has heard more than one repository (the user's choice, 20 Nov 2026), so a team with
    /// one sees nothing new.
    #[must_use]
    pub fn line_speaker(&self, entry: &Entry) -> LineSpeaker {
        self.line_speaker_in(&self.sessions_called(), entry)
    }

    /// [`Chat::line_speaker`], among the sessions' names `called` worked out.
    #[must_use]
    pub fn line_speaker_in(&self, called: &super::Called, entry: &Entry) -> LineSpeaker {
        let speaker = self.speaker_in(called, entry);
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
            gone: speaker.gone,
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
    fn a_session_at_no_desk_is_its_tools_mark_on_its_colour() {
        let mut chat = chat();
        chat.set_picture_site(Some("https://zirc.dev".into()), Some("zirc".into()));
        let face = chat.face(&Avatar::Agent {
            tool: Some(zirc_proto::CLAUDE_CODE.into()),
            hue: 42,
            owner: "ada".into(),
            session: Some("cc-598aa1".into()),
        });
        assert_eq!(
            face,
            Face::Agent {
                tool: Some(zirc_proto::CLAUDE_CODE.into()),
                hue: 42,
                // Whose it is is said in words beside it: no owner's small face.
                owner: String::new(),
                owner_initials: String::new(),
                owner_hue: nick_degrees("ada"),
                owner_photo: None,
                session: Some("cc-598aa1".into()),
                // Its own colour, and no character: faces stay on desks.
                ground: Some(42),
                character: None,
                still: None,
                initials: None,
            }
        );
        // The machine itself: its tool's mark on the muted ground, its owner's face small.
        let Face::Agent {
            ground,
            character,
            owner,
            ..
        } = chat.face(&Avatar::Agent {
            tool: None,
            hue: 60,
            owner: "ada".into(),
            session: None,
        })
        else {
            panic!("an agent's face");
        };
        assert_eq!((ground, character, owner.as_str()), (None, None, "ada"));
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
