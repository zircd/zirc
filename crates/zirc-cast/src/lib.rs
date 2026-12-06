//! zirc's character cast, kept apart from zirc-proto so that what draws it (zirc-characters)
//! is built again only when the cast changes, not with every change to the protocol (Lisa,
//! 3 Dec 2026: the renderer deployed 13 times in 12 hours). zirc-proto re-exports it whole as
//! `zirc_proto::characters`, where everything else reads it: it's declared here alone.
//!
//! The characters a coworker or a session is drawn as: forty-eight people in zirc's ink style, big
//! heads on small bodies, picked from a gallery when a coworker is hired (the user's choice, 27 Nov
//! 2026), dealt otherwise; thirteen until 2 Dec 2026, when the user asked for 48, as faces repeated. Each is drawn twice, a bust that fills its rounded square and a full figure for the
//! office's cards and the gallery, in every pose, by zirc.dev's renderer (zirc-characters) the
//! first time anyone asks ([`still_path`]): no app bundles one. People keep their own photo; agent sessions that
//! aren't a coworker keep zirc-proto's `AGENT_AVATARS` bots.

/// Each character by id, with its colour until someone picks another, a hue in degrees, one
/// of zirc-proto's `roles::HUES`, the first twelve each their own and the rest sharing them, and what
/// it shows, for a screen reader and the gallery, in the order the gallery offers them. Of the
/// first thirteen five are women, char-01, 04, 05, 06 and 13, and eight men (the user's choices,
/// 28 Nov 2026), so a name can be given a face that fits it. char-14 to char-48 were drafted by
/// the engine's `roll()` and picked by eye (2 Dec 2026): hair that stands apart from the skin,
/// a bright colour rarely and never with a beard.
/// The Android app names the ids again, as a genrule must (`CHARACTERS` in
/// oss/apps/android/BUILD.bazel), and zirc-theme-art's `STILLS` lists their stills: change all three
/// together (their tests and genrule fail otherwise).
pub const CHARACTERS: [(&str, u16, &str); 48] = [
    (
        "char-01",
        210,
        "a blond ponytail and a swept fringe, round glasses, a blue collared shirt, a lanyard, a mug",
    ),
    (
        "char-02",
        30,
        "spiky black hair swept to one side, an orange hoodie printed >_, headphones round his neck",
    ),
    (
        "char-03",
        120,
        "tight dark curls, a short beard, headphones, a green T-shirt printed { }, a laptop with stickers",
    ),
    (
        "char-04",
        270,
        "long brown hair under a purple cap, a white shirt, purple overalls printed #, a mug",
    ),
    (
        "char-05",
        330,
        "a green beanie, red braids, freckles, a wine top, a gold scarf, a lanyard",
    ),
    (
        "char-06",
        180,
        "long black hair parted at the side, a headset, a teal top printed </>, a lanyard, a laptop with stickers",
    ),
    (
        "char-07",
        60,
        "curly auburn hair, freckles, a yellow hoodie printed λ, headphones round his neck",
    ),
    (
        "char-08",
        240,
        "an orange beanie, square glasses, a navy hoodie printed &&",
    ),
    (
        "char-09",
        150,
        "white hair combed over from a side part, a short white beard, round glasses, a green top, a gold scarf, a mug",
    ),
    (
        "char-10",
        0,
        "loose dark curls, stubble, browline glasses, an orange T-shirt printed $_, a lanyard, a laptop with stickers",
    ),
    (
        "char-11",
        90,
        "spiky red hair, square glasses, a white T-shirt, teal overalls printed 01, headphones round his neck",
    ),
    (
        "char-12",
        300,
        "an orange cap worn backwards, a short beard, a headset, a dark shirt printed 0x, a mug",
    ),
    (
        "char-13",
        330,
        "long dark brown hair parted in the middle with caramel ends, sunglasses pushed up on her head, green eyes, a black V-neck, grey joggers",
    ),
    (
        "char-14",
        0,
        "a green cap worn backwards, earrings, a white hoodie, a headset, a laptop with stickers, a mug",
    ),
    (
        "char-15",
        150,
        "a navy cap over long black hair, freckles, round glasses, a teal V-neck, a laptop with stickers, a mug",
    ),
    (
        "char-16",
        300,
        "a blond ponytail, a rust hoodie, headphones round the neck",
    ),
    (
        "char-17",
        90,
        "wavy purple hair with blond ends, freckles, sunglasses pushed up, a rust hoodie printed >_, a lanyard",
    ),
    (
        "char-18",
        240,
        "spiky black hair, a navy hoodie, a headset, a mug",
    ),
    (
        "char-19",
        30,
        "a purple beanie, square glasses, an orange shirt under overalls",
    ),
    (
        "char-20",
        180,
        "a shaved head, a short beard, a wine shirt under overalls, headphones round the neck",
    ),
    (
        "char-21",
        330,
        "spiky teal hair swept to one side, a yellow hoodie printed >_",
    ),
    (
        "char-22",
        120,
        "cropped red hair, stubble, round glasses, a green top and a scarf, a laptop with stickers, a mug",
    ),
    (
        "char-23",
        270,
        "tight black curls, a short beard, a green T-shirt",
    ),
    (
        "char-24",
        60,
        "loose dark brown curls, square glasses, earrings, a rust T-shirt printed </>",
    ),
    (
        "char-25",
        210,
        "an orange beanie with braids, freckles, a green shirt under overalls printed &&",
    ),
    (
        "char-26",
        0,
        "long black hair, a yellow hoodie, a headset, a lanyard",
    ),
    (
        "char-27",
        150,
        "loose black curls, a moustache, browline glasses, a green collared shirt printed >_, headphones round the neck",
    ),
    (
        "char-28",
        300,
        "a chestnut ponytail, sunglasses pushed up, a black T-shirt printed λ, a mug",
    ),
    (
        "char-29",
        90,
        "cropped brown hair, freckles, sunglasses pushed up, a rust T-shirt printed </>, headphones round the neck, a lanyard, a mug",
    ),
    (
        "char-30",
        240,
        "short black hair, sunglasses pushed up, a white shirt under overalls printed >_, a lanyard, a mug",
    ),
    (
        "char-31",
        30,
        "dark brown hair in a bun, square glasses, a wine T-shirt printed λ, a mug",
    ),
    (
        "char-32",
        180,
        "dark brown hair in a bun, a goatee, earrings, a black hoodie, headphones round the neck, a mug",
    ),
    (
        "char-33",
        330,
        "curly dark brown hair, sunglasses pushed up, a black top and a scarf printed #, a lanyard",
    ),
    (
        "char-34",
        120,
        "cropped dark brown hair, earrings, a navy collared shirt printed </>, a mug",
    ),
    (
        "char-35",
        270,
        "wavy dark brown hair, freckles, an indigo shirt under overalls printed λ, headphones round the neck, a laptop with stickers, a mug",
    ),
    (
        "char-36",
        60,
        "a black ponytail, sunglasses pushed up, a yellow hoodie printed &&, a headset, a lanyard",
    ),
    (
        "char-37",
        210,
        "curly blond hair, earrings, an indigo top and a scarf printed 0x, a mug",
    ),
    (
        "char-38",
        0,
        "long auburn hair, stubble, a white hoodie, headphones, a laptop with stickers",
    ),
    (
        "char-39",
        150,
        "curly dark brown hair, stubble, a teal T-shirt printed </>",
    ),
    (
        "char-40",
        300,
        "short dark brown hair, a short beard, a green T-shirt printed </>, a headset, a mug",
    ),
    (
        "char-41",
        90,
        "wavy dark brown hair, browline glasses, an orange T-shirt printed λ",
    ),
    (
        "char-42",
        240,
        "a green beanie, an indigo hoodie, a lanyard, a mug",
    ),
    (
        "char-43",
        30,
        "long blond hair, a white hoodie, a headset, a laptop with stickers, a mug",
    ),
    (
        "char-44",
        180,
        "a teal cap over long black hair, earrings, a rust hoodie printed #",
    ),
    (
        "char-45",
        330,
        "loose dark brown curls, browline glasses, earrings, a black T-shirt",
    ),
    (
        "char-46",
        120,
        "a black ponytail, sunglasses pushed up, an indigo top and a scarf, a laptop with stickers",
    ),
    (
        "char-47",
        270,
        "cropped black hair, a short beard, an orange top and a scarf printed $_, a lanyard, a mug",
    ),
    (
        "char-48",
        60,
        "spiky blond hair swept to one side, earrings, an orange shirt under overalls, a headset",
    ),
];

/// How a character is drawn for how its desk stands: the same person at rest, at work, asking,
/// and asleep at an empty desk, a still of its own for each (the user's choices, 1 Dec
/// 2026: "let's use the variations too, I love the \"Desk empty\" support"). zirc-chat's
/// `DeskState` says which. zirc-theme-art draws them by [`Pose::name`], which its `POSES` and
/// the engine's `DESK` (characters/render/engine.js) name again, as neither can read this:
/// change all three together (zirc-theme-art's tests fail otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// At its desk with nothing in progress, or wherever its desk isn't the point: beside a
    /// message, in the gallery.
    Idle,
    /// On something: eyes down, headphones on for one that wears them.
    Working,
    /// It asked the person something: a hand up.
    Asked,
    /// Nobody at the desk: asleep.
    Empty,
}

impl Pose {
    /// Every pose, in the order zirc-theme-art draws them.
    pub const ALL: [Self; 4] = [Self::Idle, Self::Working, Self::Asked, Self::Empty];

    /// Its name in a still's file: `working`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Asked => "asked",
            Self::Empty => "empty",
        }
    }
}

/// The still the character `id` is drawn from in `pose`, by what its files' names start with
/// ([`STILLS_PATH`]): `char-07` at rest, as before there were poses, so a page from an earlier
/// build still finds it; `char-07-working` otherwise.
#[must_use]
pub fn still(id: &str, pose: Pose) -> String {
    match pose {
        Pose::Idle => id.to_owned(),
        pose => format!("{id}-{}", pose.name()),
    }
}

/// The characters only ever picked, never dealt: char-13, Weronika's (28 Nov 2026).
pub const PICKED_ONLY: [&str; 1] = ["char-13"];

/// The characters [`deal`] deals from: every one of [`CHARACTERS`] but those [`PICKED_ONLY`],
/// in their order. A session or coworker dealt one before the cast grew to 48 (2 Dec 2026) was
/// dealt another once, as the user chose then: everyone drawn from all of them.
pub fn dealt() -> impl Iterator<Item = &'static str> {
    CHARACTERS
        .iter()
        .map(|(character, ..)| *character)
        .filter(|character| !PICKED_ONLY.contains(character))
}

/// `id` as one of [`CHARACTERS`], whatever its case; `None` for one that isn't.
#[must_use]
pub fn character(id: &str) -> Option<&'static str> {
    let id = id.trim();
    CHARACTERS
        .iter()
        .map(|(character, ..)| *character)
        .find(|character| character.eq_ignore_ascii_case(id))
}

/// The colour `id` has until someone picks another ([`CHARACTERS`]); `None` for one that
/// isn't a character.
#[must_use]
pub fn hue(id: &str) -> Option<u16> {
    let id = character(id)?;
    CHARACTERS
        .iter()
        .find_map(|(character, hue, _)| (*character == id).then_some(*hue))
}

/// The character dealt to `who`, a session's id or a coworker's name, from those not in
/// `taken`, or from all of them when every one is: the same for the same `who` and `taken`,
/// so every app deals the same. A session at no desk is drawn as one (the user's choice,
/// 27 Nov 2026: a dealt character, never one a coworker of the office has), and so is a
/// coworker that hasn't picked one.
#[must_use]
pub fn deal<'a>(who: &str, taken: impl IntoIterator<Item = &'a str>) -> &'static str {
    let taken: Vec<&str> = taken.into_iter().collect();
    let free: Vec<&'static str> = dealt()
        .filter(|character| !taken.contains(character))
        .collect();
    let from = if free.is_empty() {
        dealt().collect()
    } else {
        free
    };
    let hash = who.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    from[usize::try_from(hash).unwrap_or_default() % from.len()]
}

/// The characters an office's coworkers are drawn as, by name, from each one's name and the
/// picture it picked, if any: the character it picked, else one dealt by its name from those
/// no other coworker picked or was dealt before it, in its name's order ([`deal`]). Every
/// app draws a coworker as it, and its server says it to zirc.dev.
#[must_use]
pub fn of_coworkers<'a>(
    coworkers: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
) -> Vec<(String, &'static str)> {
    let mut coworkers: Vec<(&str, Option<&str>)> = coworkers.into_iter().collect();
    coworkers.sort_by_key(|(name, _)| *name);
    let mut all: Vec<(String, &'static str)> = coworkers
        .iter()
        .filter_map(|(name, picked)| Some(((*name).to_owned(), character((*picked)?)?)))
        .collect();
    for (name, _) in &coworkers {
        if all.iter().any(|(known, _)| known == name) {
            continue;
        }
        let dealt = deal(name, all.iter().map(|(_, c)| *c));
        all.push(((*name).to_owned(), dealt));
    }
    all
}

/// Where zirc.dev serves the characters' stills, as `<still>-bust-<side>.webp` (128, 256 and
/// 512) and `<still>-full-<width>.webp` (256, 512 and 1024), `<still>` a character in a pose
/// ([`still`]), and where both web apps load them from, the web chat
/// embedded in zirc.dev's pages and alone: names that stay from build to build, so a page from
/// one build still finds them on a server of the next, as it didn't when the web chat bundled
/// copies named by their build's hashes (29 Nov 2026). Copied where a file can't read it, each
/// saying so: web/BUILD.bazel's `:characters`, web/next.config.mjs and oss/web/e2e/serve.mjs.
pub const STILLS_PATH: &str = "/characters";

/// The cast's version: the first ten hex digits of the SHA-256 of the characters' engine and
/// then their records (zirc-theme-art's `characters/render/engine.js` and `cast.js`) and then
/// their desk pictures' rooms (zirc-theme's `Character::rooms_js`), which
/// zirc-characters serves its pictures under, `/characters/v<version>/<name>`, so a picture's
/// address changes whenever how it's drawn does and every one may be kept for ever (the
/// user's choice, 1 Dec 2026: "let's include versions in the addresses"). zirc-characters'
/// tests/version.rs fails, saying the value, until it's the files'.
pub const CAST_VERSION: &str = "4d061ddccf";

/// Which of a character's three pictures (the user's choice, 5 Dec 2026: "separate the bust
/// picture from the desk picture"): its bust, the figure alone on nothing, which every app draws
/// on the character's soft-light ground wherever it's small; its scene, seated at its desk, the
/// big picture of a desk's profile and its details panel alone; or its standing figure, kept
/// though nothing shows it yet (the user's word: "they are cool"). zirc-characters draws each
/// once, as its master ([`Kind::master`]), and imgproxy resizes it to [`Kind::sizes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Square: the figure's head and shoulders on nothing, framed so its hair is never cut off,
    /// for every row, badge and avatar, at any size, on the character's ground (zirc-theme's
    /// `.zirc-character-ground`, lit from behind in its hue).
    Bust,
    /// The standing figure on its own, four wide by five high: what `full` was before desks, so
    /// an app from before still gets a figure.
    Full,
    /// The whole scene at its desk, four wide by three high ([`Kind::aspect`]), only for a
    /// desk's profile and its details panel.
    Scene,
}

impl Kind {
    /// Every kind, as zirc-characters draws them.
    pub const ALL: [Self; 3] = [Self::Bust, Self::Full, Self::Scene];

    /// Its name in a picture's file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bust => "bust",
            Self::Full => "full",
            Self::Scene => "scene",
        }
    }

    /// The kind named `name` ([`Kind::name`]).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Its width to its height.
    #[must_use]
    pub const fn aspect(self) -> (u32, u32) {
        match self {
            Self::Bust => (1, 1),
            Self::Full => (4, 5),
            Self::Scene => (4, 3),
        }
    }

    /// The widths it's drawn at, in pixels, the smaller first: zirc-characters' too, and
    /// imgproxy's presets for them (deploy/media/imgproxy.yaml), a copy its config can't avoid.
    #[must_use]
    pub const fn sizes(self) -> [u32; 2] {
        match self {
            Self::Bust => [128, 256],
            Self::Full | Self::Scene => [256, 512],
        }
    }

    /// The width of its one drawn master, kept in the bucket and resized by imgproxy to any
    /// of [`Kind::sizes`] (the user's choice, 3 Dec 2026: "generate just one image and use
    /// imgproxy for resizing", at twice today's widest).
    #[must_use]
    pub const fn master(self) -> u32 {
        match self {
            Self::Bust => 512,
            Self::Full | Self::Scene => 1024,
        }
    }

    /// The width to fetch for one drawn `pixels` wide: the smallest of [`Kind::sizes`] that's
    /// enough, or the master itself past them (a desk's badge, about 166 points, at 2x).
    #[must_use]
    pub const fn size_for(self, pixels: u32) -> u32 {
        let [small, large] = self.sizes();
        if pixels <= small {
            small
        } else if pixels <= large {
            large
        } else {
            self.master()
        }
    }
}

/// How high a character sits at its desk in its scene, chosen for each character in the
/// character maker and saved in its record as `seat` (the user's choice, 5 Dec 2026, made as
/// the Low crop): all that's left of the crops once the bust stopped being cut from the scene.
/// zirc-characters' worker page and the maker read them from [`seats_js`], never a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    /// The default: head and shoulders over the desk's edge.
    Usual,
    /// Sitting low, only the eyes and the top of the head over the desk's edge, the mouth
    /// hidden.
    Low,
}

impl Seat {
    /// Every seat, as the maker offers them, the default first.
    pub const ALL: [Self; 2] = [Self::Usual, Self::Low];

    /// Its name in a record's `seat`, which the engine reads.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Usual => "usual",
            Self::Low => "low",
        }
    }

    /// What the maker calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Usual => "Usual",
            Self::Low => "Low",
        }
    }

    /// The seat named `name`, or the default for none or one unknown.
    #[must_use]
    pub fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|seat| Some(seat.name()) == name)
            .unwrap_or(Self::Usual)
    }
}

/// The seats as a script for zirc-characters' worker page and the maker, which load it before
/// the engine: `window.SEATS`, each one's label by its name, the default first.
#[must_use]
pub fn seats_js() -> String {
    let seats = Seat::ALL
        .map(|seat| format!("{:?}: {:?}", seat.name(), seat.label()))
        .join(", ");
    format!("window.SEATS = {{ {seats} }};\n")
}

/// Where zirc.dev says each character's token, by id, as [`Tokens`]: what its pictures are
/// addressed by now, the cast's version until zirc's admins save it in the character maker and
/// one of its own from then on (zirc.dev's lib/characters.ts). Every app asks it when it loads
/// an office (the user's choice, 2 Dec 2026: "Apps ask zirc.dev"), so a saved character shows
/// at once; anyone may ask, as anyone may fetch a picture.
pub const TOKENS_PATH: &str = "/characters/tokens";

/// How long an app keeps what [`TOKENS_PATH`] said before asking again, in seconds: zirc.dev
/// answers it kept for as long.
pub const TOKENS_KEPT_SECONDS: u64 = 30;

/// How long a character's id is, `char-07`: what a still's name starts with ([`still`]).
const ID_LENGTH: usize = "char-00".len();

/// Each character's token, by id, as [`TOKENS_PATH`] answers: `{"tokens": {"char-07": …}}`.
/// One it doesn't name is drawn at [`CAST_VERSION`], as before anyone saved it, and so is every
/// one while it hasn't been asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Tokens {
    /// Each character's token, by id.
    #[serde(default)]
    pub tokens: std::collections::BTreeMap<String, String>,
}

impl Tokens {
    /// The token `still`'s pictures are addressed by: its character's, or the cast's version.
    #[must_use]
    pub fn of(&self, still: &str) -> &str {
        still
            .get(..ID_LENGTH)
            .and_then(|id| self.tokens.get(id))
            .filter(|token| {
                token.len() == CAST_VERSION.len() && token.bytes().all(|b| b.is_ascii_hexdigit())
            })
            .map_or(CAST_VERSION, String::as_str)
    }
}

/// How every still's picture is kept and served (the user's choice, 3 Dec 2026: WebP, drawn
/// losslessly, so it looks as the PNGs did): its files' extension.
pub const STILL_EXTENSION: &str = "webp";

/// [`STILL_EXTENSION`]'s media type, as it's served.
pub const STILL_TYPE: &str = "image/webp";

/// The file of `still`'s picture as `kind`, `size` pixels wide: `char-07-working-bust-256.webp`.
#[must_use]
pub fn still_file(still: &str, kind: Kind, size: u32) -> String {
    format!("{still}-{}-{size}.{STILL_EXTENSION}", kind.name())
}

/// Where zirc.dev serves `still` (a character in a pose, [`still`]) as `kind`, `size` pixels
/// wide, from its address: `/characters/v<token>/char-07-working-bust-256.webp`, its
/// character's token from `tokens` ([`Tokens::of`]), drawn by zirc-characters when it's first
/// asked for and kept for ever after, as the address changes with the character. Every app
/// loads it from there: the web apps by [`still_typescript`], the others through zirc-app's
/// media.
#[must_use]
pub fn still_path(still: &str, kind: Kind, size: u32, tokens: &Tokens) -> String {
    format!(
        "{STILLS_PATH}/v{}/{}",
        tokens.of(still),
        still_file(still, kind, size)
    )
}

/// The file of a still's picture as tests have it, whatever width `file` asks for
/// (`char-07-working-bust-128.webp`): the widest of its kind, `char-07-working-bust-256.webp`,
/// which [`packed_names`] lists and the apps scale as they draw. `None` for a name that's no
/// picture's.
#[must_use]
pub fn packed_name(file: &str) -> Option<String> {
    let (rest, _) = file
        .strip_suffix(&format!(".{STILL_EXTENSION}"))?
        .rsplit_once('-')?;
    let kind = Kind::ALL
        .into_iter()
        .find(|kind| rest.ends_with(&format!("-{}", kind.name())))?;
    let still = rest.strip_suffix(&format!("-{}", kind.name()))?;
    Some(still_file(still, kind, kind.sizes()[1]))
}

/// The characters tests' builds draw: every other one stands in as one of these
/// ([`stand_in`]). The user's choice, 5 Dec 2026: CI draws one or two characters, not the 48,
/// whose 576 stills took CI's Mac about 80 minutes in software; anything real draws its
/// stills when they're asked for (zirc-characters' server).
pub const DRAWN_FOR_TESTS: [&str; 2] = ["char-07", "char-12"];

/// The characters a build for screenshots draws besides ([`Drawn::Shots`]): those at the desks
/// of the office the apps' screenshots show (the phones' core's `FakeNetwork::office`, whose
/// test holds it to this), so each desk has its own face there (the user, 6 Dec 2026, of the
/// home page's Mac: "three of the desks have the same avatar").
pub const DRAWN_FOR_SHOTS: [&str; 2] = ["char-06", "char-10"];

/// Which characters a pack's build draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// [`DRAWN_FOR_TESTS`] alone: what tests are given.
    Tests,
    /// [`DRAWN_FOR_SHOTS`] too: what a build that takes screenshots for people is given.
    Shots,
}

impl Drawn {
    /// Whether `id` is drawn as itself.
    fn draws(self, id: &str) -> bool {
        DRAWN_FOR_TESTS.contains(&id) || (self == Self::Shots && DRAWN_FOR_SHOTS.contains(&id))
    }
}

/// The character `id` is drawn as in a `drawn` build: itself if it's one that's drawn, else one
/// of [`DRAWN_FOR_TESTS`] by its place in [`CHARACTERS`], so neighbours differ.
#[must_use]
pub fn stand_in(id: &str, drawn: Drawn) -> &'static str {
    let at = CHARACTERS
        .iter()
        .position(|(character, ..)| *character == id)
        .unwrap_or_default();
    CHARACTERS
        .iter()
        .map(|(character, ..)| *character)
        .find(|character| *character == id && drawn.draws(id))
        .unwrap_or(DRAWN_FOR_TESTS[at % DRAWN_FOR_TESTS.len()])
}

/// Every still's picture tests are given, each with the one drawn for it, its [`stand_in`]'s,
/// drawn once when they're built by zirc-characters (its `--draw`) and never checked in: each
/// character in each pose, as a bust and whole, at its widest. Every name is packed, so
/// what reads the pack finds any character's (`packed_name`, the web tests' server).
#[must_use]
pub fn packed_stills(drawn: Drawn) -> Vec<(String, String)> {
    let mut names = Vec::new();
    for (id, ..) in CHARACTERS {
        for pose in Pose::ALL {
            for kind in Kind::ALL {
                names.push((
                    still_file(&still(id, pose), kind, kind.sizes()[1]),
                    still_file(&still(stand_in(id, drawn), pose), kind, kind.sizes()[1]),
                ));
            }
        }
    }
    names
}

/// The names of every still's picture tests are given ([`packed_stills`]).
#[must_use]
pub fn packed_names() -> Vec<String> {
    packed_stills(Drawn::Tests)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// What a still's file is made from (the user's choice, 3 Dec 2026: one drawn image per still,
/// resized by imgproxy): its master's file ([`Kind::master`]), the width asked and the format,
/// `webp`, or `png` as apps from before WebP ask. `None` for a name that's no still's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The master's file: `char-07-working-bust-512.webp`.
    pub master: String,
    /// The width asked for.
    pub width: u32,
    /// `webp` or `png`.
    pub format: &'static str,
}

/// [`Made`] of the still's file `file`: `char-07-working-bust-128.png` is
/// `char-07-working-bust-512.webp` at 128 as `png`.
#[must_use]
pub fn made_from(file: &str) -> Option<Made> {
    let (stem, format) = match file.strip_suffix(&format!(".{STILL_EXTENSION}")) {
        Some(stem) => (stem, STILL_EXTENSION),
        None => (file.strip_suffix(".png")?, "png"),
    };
    let (rest, width) = stem.rsplit_once('-')?;
    let width: u32 = width.parse().ok()?;
    let kind = Kind::ALL
        .into_iter()
        .find(|kind| rest.ends_with(&format!("-{}", kind.name())))?;
    let still = rest.strip_suffix(&format!("-{}", kind.name()))?;
    (kind.sizes().contains(&width) || width == kind.master()).then(|| Made {
        master: still_file(still, kind, kind.master()),
        width,
        format,
    })
}

/// Every still's master ([`Kind::master`]): each character in each pose, as a bust and whole, one
/// drawing each ([`still_file`]), what a cast version's stills are kept as in a bucket.
#[must_use]
pub fn master_files() -> Vec<String> {
    let mut files = Vec::new();
    for (id, ..) in CHARACTERS {
        for pose in Pose::ALL {
            for kind in Kind::ALL {
                files.push(still_file(&still(id, pose), kind, kind.master()));
            }
        }
    }
    files
}

/// Pictures as one file, for a test build to carry: each as its name's length, its name,
/// its PNG's length and its PNG, the lengths four bytes each, the low byte first.
#[must_use]
pub fn pack(pictures: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut packed = Vec::new();
    for (name, png) in pictures {
        for part in [name.as_bytes(), png.as_slice()] {
            packed.extend(u32::try_from(part.len()).unwrap_or(0).to_le_bytes());
            packed.extend(part);
        }
    }
    packed
}

/// What [`pack`] packed: each picture's name and PNG, as far as the file holds whole ones.
#[must_use]
pub fn packed(mut pack: &[u8]) -> Vec<(&str, &[u8])> {
    let mut part = || {
        let (length, rest) = pack.split_first_chunk::<4>()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        pack = rest;
        Some(part)
    };
    let mut pictures = Vec::new();
    while let (Some(name), Some(png)) = (part(), part()) {
        if let Ok(name) = std::str::from_utf8(name) {
            pictures.push((name, png));
        }
    }
    pictures
}

/// [`still_path`] as TypeScript, for both web apps' generated files: `characterStill`, at the
/// tokens `setCharacterTokens` was last given, which a page asks [`TOKENS_PATH`] for when it
/// loads an office (`CHARACTER_TOKENS_PATH`, kept `CHARACTER_TOKENS_KEPT_SECONDS`); before
/// then, the cast's version.
#[must_use]
pub fn still_typescript() -> Vec<String> {
    vec![
        format!("const CHARACTER_TOKENS_PATH = {TOKENS_PATH:?};"),
        format!("const CHARACTER_TOKENS_KEPT_SECONDS = {TOKENS_KEPT_SECONDS};"),
        "let characterTokens: Readonly<Record<string, string>> = {};".to_owned(),
        "function setCharacterTokens(tokens: Readonly<Record<string, string>>): void { characterTokens = tokens; }".to_owned(),
        {
            let sizes = Kind::ALL
                .map(|kind| format!("{}: {:?}", kind.name(), kind.sizes()))
                .join(", ");
            let masters = Kind::ALL
                .map(|kind| format!("{}: {}", kind.name(), kind.master()))
                .join(", ");
            let kinds = Kind::ALL.map(Kind::name).join("|");
            format!(
                "function characterMade(file: string): {{ master: string; width: number; format: \"{STILL_EXTENSION}\" | \"png\" }} | null {{ const asked = /^(.+)-({kinds})-(\\d+)\\.({STILL_EXTENSION}|png)$/.exec(file); if (!asked) return null; const [, still, kind, width, format] = asked; const sizes: Record<string, number[]> = {{ {sizes} }}; const master: Record<string, number> = {{ {masters} }}; if (!sizes[kind].includes(Number(width)) && Number(width) !== master[kind]) return null; return {{ master: `${{still}}-${{kind}}-${{master[kind]}}.{STILL_EXTENSION}`, width: Number(width), format: format as \"{STILL_EXTENSION}\" | \"png\" }}; }}"
            )
        },
        format!(
            "function characterStill(still: string, kind: {union}, size: number): string {{ const token = characterTokens[still.slice(0, {ID_LENGTH})]; return `{STILLS_PATH}/v${{token !== undefined && /^[0-9a-f]{{{len}}}$/.test(token) ? token : {CAST_VERSION:?}}}/${{still}}-${{kind}}-${{size}}.{STILL_EXTENSION}`; }}",
            union = Kind::ALL.map(|kind| format!("{:?}", kind.name())).join(" | "),
            len = CAST_VERSION.len()
        ),
        // Kind::size_for of the bust, drawn `points` wide at any size: its picture at 1x and 2x.
        format!(
            "function characterBust(still: string, points: number): {{ src: string; srcSet: string }} {{ const width = (pixels: number) => (pixels <= {small} ? {small} : pixels <= {large} ? {large} : {master}); const one = characterStill(still, \"bust\", width(points)); return {{ src: one, srcSet: `${{one}} 1x, ${{characterStill(still, \"bust\", width(points * 2))}} 2x` }}; }}",
            small = Kind::Bust.sizes()[0],
            large = Kind::Bust.sizes()[1],
            master = Kind::Bust.master(),
        ),
        // Kind::aspect of the whole scene, as CSS's aspect-ratio has it.
        format!(
            "const CHARACTER_SCENE_ASPECT = \"{} / {}\";",
            Kind::Scene.aspect().0,
            Kind::Scene.aspect().1
        ),
    ]
}

/// The characters as TypeScript, for the web apps' generated files: `COWORKER_CHARACTERS`,
/// and [`still_typescript`].
#[must_use]
pub fn typescript() -> Vec<String> {
    vec![
        format!(
            "const COWORKER_CHARACTERS: readonly {{ id: string; hue: number; shows: string }}[] = [{}];",
            CHARACTERS
                .map(|(id, hue, shows)| format!("{{ id: {id:?}, hue: {hue}, shows: {shows:?} }}"))
                .join(", ")
        ),
    ]
    .into_iter()
    .chain(still_typescript())
    .chain([
        // What a character's token is made from, with its record, once it's been saved
        // (zirc.dev's lib/characters.ts); a character nobody saved is drawn at this version.
        format!("const CAST_VERSION = {CAST_VERSION:?};"),
    ])
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_casts_version_is_ten_hex_digits() {
        assert_eq!(CAST_VERSION.len(), 10);
        assert!(
            CAST_VERSION
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    #[test]
    fn a_still_is_named_by_its_character_and_its_pose_and_plainly_at_rest() {
        assert_eq!(still("char-07", Pose::Idle), "char-07");
        assert_eq!(still("char-07", Pose::Working), "char-07-working");
        assert_eq!(still("char-13", Pose::Empty), "char-13-empty");
        assert_eq!(Pose::ALL.map(Pose::name).len(), 4);
    }

    #[test]
    fn a_still_is_at_its_characters_token_or_the_casts_version() {
        let none = Tokens::default();
        assert_eq!(
            still_path("char-07-working", Kind::Bust, 256, &none),
            format!("/characters/v{CAST_VERSION}/char-07-working-bust-256.webp")
        );
        let tokens: Tokens =
            serde_json::from_str(r#"{"tokens": {"char-07": "0123456789", "char-08": "../x"}}"#)
                .unwrap();
        assert_eq!(
            still_path("char-07-working", Kind::Full, 512, &tokens),
            "/characters/v0123456789/char-07-working-full-512.webp"
        );
        assert_eq!(tokens.of("char-07"), "0123456789");
        assert_eq!(tokens.of("char-08-asked"), CAST_VERSION);
        assert_eq!(tokens.of("char-12"), CAST_VERSION);
        let typescript = still_typescript().join("\n");
        assert!(typescript.contains(&format!("still.slice(0, {ID_LENGTH})")));
        assert!(typescript.contains(&format!(
            "{CAST_VERSION:?}}}/${{still}}-${{kind}}-${{size}}.webp"
        )));
        assert!(typescript.contains(TOKENS_PATH));
    }

    #[test]
    fn small_pictures_are_the_bust_and_the_scene_is_four_by_three() {
        assert_eq!(Kind::ALL.map(Kind::name), ["bust", "full", "scene"]);
        assert_eq!(Kind::named("face"), None);
        assert_eq!(Kind::Bust.aspect(), (1, 1));
        assert_eq!(Kind::Scene.aspect(), (4, 3));
        assert_eq!(Kind::Full.aspect(), (4, 5));
    }

    #[test]
    fn a_seat_is_named_or_the_default() {
        assert_eq!(Seat::named(None), Seat::Usual);
        assert_eq!(Seat::named(Some("low")), Seat::Low);
        assert_eq!(Seat::named(Some("sideways")), Seat::Usual);
    }

    #[test]
    fn the_engine_and_the_web_apps_read_the_seats_and_kinds_from_here() {
        assert_eq!(
            seats_js(),
            "window.SEATS = { \"usual\": \"Usual\", \"low\": \"Low\" };\n"
        );
        let typescript = still_typescript().join("\n");
        assert!(typescript.contains(r#"kind: "bust" | "full" | "scene", size: number"#));
        assert!(typescript.contains("(pixels <= 128 ? 128 : pixels <= 256 ? 256 : 512)"));
        assert!(typescript.contains("CHARACTER_SCENE_ASPECT = \"4 / 3\""));
    }

    #[test]
    fn a_still_is_fetched_at_the_smallest_width_enough() {
        assert_eq!(Kind::Bust.size_for(96), 128);
        assert_eq!(Kind::Bust.size_for(200), 256);
        assert_eq!(Kind::Bust.size_for(332), 512);
        assert_eq!(Kind::Full.size_for(600), 1024);
    }

    #[test]
    fn pictures_pack_into_one_file_and_out_again() {
        let pictures = vec![
            ("a.png".to_owned(), vec![1, 2, 3]),
            ("b.png".to_owned(), vec![]),
        ];
        let file = pack(&pictures);
        assert_eq!(
            packed(&file),
            [("a.png", &[1u8, 2, 3][..]), ("b.png", &[][..])]
        );
        // A file cut short gives what's whole.
        assert_eq!(packed(&file[..file.len() - 3]).len(), 1);
        assert_eq!(packed_names().len(), CHARACTERS.len() * Pose::ALL.len() * 3);
        assert_eq!(
            packed_name("char-07-working-bust-128.webp").as_deref(),
            Some("char-07-working-bust-256.webp")
        );
        assert!(packed_names().contains(&"char-13-empty-full-512.webp".to_owned()));
        assert_eq!(packed_name("char-07.png"), None);
    }

    #[test]
    fn tests_draw_two_characters_that_every_other_stands_in_as() {
        let drawn: std::collections::BTreeSet<String> = packed_stills(Drawn::Tests)
            .into_iter()
            .map(|(_, drawn)| drawn)
            .collect();
        assert_eq!(drawn.len(), DRAWN_FOR_TESTS.len() * Pose::ALL.len() * 3);
        for file in &drawn {
            assert!(
                DRAWN_FOR_TESTS
                    .iter()
                    .any(|id| file.starts_with(&format!("{id}-"))),
                "{file}"
            );
        }
        assert_eq!(stand_in("char-07", Drawn::Tests), "char-07");
        assert_eq!(stand_in("char-12", Drawn::Tests), "char-12");
        assert_ne!(
            stand_in("char-01", Drawn::Tests),
            stand_in("char-02", Drawn::Tests)
        );
    }

    #[test]
    fn a_build_for_screenshots_draws_the_shown_desks_own_characters_too() {
        for id in DRAWN_FOR_SHOTS {
            assert_ne!(stand_in(id, Drawn::Tests), id);
            assert_eq!(stand_in(id, Drawn::Shots), id);
        }
        assert_eq!(stand_in("char-07", Drawn::Shots), "char-07");
        // Every name is packed either way: only what's drawn for it differs.
        assert_eq!(
            packed_stills(Drawn::Shots).len(),
            packed_stills(Drawn::Tests).len()
        );
    }

    #[test]
    fn each_still_is_made_from_its_one_master() {
        // One master of each still: 48 characters, 5 poses, 3 kinds.
        assert_eq!(master_files().len(), CHARACTERS.len() * Pose::ALL.len() * 3);
        assert_eq!(made_from("char-07-face-64.webp"), None);
        assert!(master_files().contains(&"char-13-empty-full-1024.webp".to_owned()));
        assert!(master_files().contains(&"char-13-empty-bust-512.webp".to_owned()));
        // A file any app asks for is made from its master, as WebP or, as apps from before ask, PNG.
        assert_eq!(
            made_from("char-07-working-bust-128.png"),
            Some(Made {
                master: "char-07-working-bust-512.webp".to_owned(),
                width: 128,
                format: "png",
            })
        );
        assert_eq!(
            made_from("char-07-full-512.webp").map(|m| m.master),
            Some("char-07-full-1024.webp".to_owned())
        );
        assert_eq!(made_from("char-07-bust-4096.webp"), None);
    }

    #[test]
    fn finds_a_character_by_id_and_a_name_its_own() {
        assert_eq!(character(" CHAR-07 "), Some("char-07"));
        assert_eq!(character("fixer"), None);
        assert_eq!(hue("char-10"), Some(0));
        assert_eq!(hue("char-13"), Some(330));
        assert_eq!(hue("char-49"), None);
    }

    #[test]
    fn deals_the_same_character_every_time_and_none_thats_taken() {
        assert_eq!(deal("cc-598aa1", []), deal("cc-598aa1", []));
        let all: Vec<&str> = CHARACTERS.iter().map(|(id, ..)| *id).collect();
        let (taken, left) = all.split_at(47);
        assert_eq!(deal("cc-598aa1", taken.iter().copied()), left[0]);
        assert!(
            (0..400).all(|n| deal(&format!("cc-{n}"), all.iter().copied()) != "char-13"),
            "char-13 is never dealt, all taken or not"
        );
        assert!(character(deal("cc-598aa1", all.iter().copied())).is_some());
        let dealt: Vec<&str> = (0..40).map(|n| deal(&format!("cc-{n}"), [])).collect();
        assert!(
            dealt.iter().any(|id| *id != dealt[0]),
            "spread over the cast"
        );
    }
}
