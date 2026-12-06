//! What each known tool posts to a role's address, read into what reaches the role
//! ([`Read`]): Sentry's issue, error and event alerts (its integration's webhooks, and the
//! older `WebHooks` plugin's), GitHub's issues, pull requests, reviews and Dependabot alerts,
//! Linear's Issue webhooks and `PagerDuty`'s v3 incident webhooks. Anything else is a message,
//! as it was sent.
//!
//! A tool that signs its posts is checked where the server has the secret it signs with
//! ([`Signing`]): GitHub's with the address's own secret, which its webhook is set up with,
//! and Sentry's, Linear's and `PagerDuty`'s with their own, once zirc.dev gives them. Nothing a
//! tool sends is logged.

use std::collections::BTreeMap;

use serde_json::Value;
use zirc_proto::inbound::{
    GITHUB_ALERT, GITHUB_ISSUES, GITHUB_PULL_REQUEST, GITHUB_REVIEW, GITHUB_REVIEW_COMMENT,
    MAX_MESSAGE, Signs, Tool,
};
use zirc_proto::job_report::{JobReport, Subject};

/// What a post comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// Something to report to the role: a new error, issue or incident.
    Report(Box<JobReport>),
    /// A test, as GitHub's ping: heard, and nobody woken.
    Test,
    /// Something the tool sends that no role is woken for, such as a comment, or what it
    /// reported resolved there: nothing is open here to close.
    Ignored,
}

/// Why a post is refused: signed wrongly, or should be signed and isn't; or not what its tool
/// sends, or saying nothing.
pub use zirc_proto::inbound::Refusal as Refused;

/// The secrets posts may be signed with.
#[derive(Debug, Clone, Copy)]
pub struct Signing<'a> {
    /// The address's own secret, as the post came to it.
    pub address: &'a str,
    /// Each tool's own signing secret, where zirc.dev gave it.
    pub tools: &'a BTreeMap<Tool, String>,
}

impl Signing<'_> {
    /// The secret `tool` signs with, where the server has it: its own, or for GitHub, the
    /// address's.
    fn of(&self, tool: Tool) -> Option<&str> {
        match tool.signs()? {
            Signs::Address => Some(self.address),
            Signs::Own => self.tools.get(&tool).map(String::as_str),
        }
    }
}

/// Which tool posted, from its headers (`header` answers one by its lowercase name) and,
/// for Sentry's plugin and `PagerDuty`, its body.
#[must_use]
pub fn tool_of(header: &dyn Fn(&str) -> Option<String>, body: &Value) -> Tool {
    if header("sentry-hook-resource").is_some() {
        return Tool::Sentry;
    }
    if header("x-github-event").is_some() {
        return Tool::Github;
    }
    if header("linear-event").is_some() || header("linear-signature").is_some() {
        return Tool::Linear;
    }
    if header("x-pagerduty-signature").is_some()
        || body["event"]["event_type"].is_string() && body["event"]["resource_type"].is_string()
    {
        return Tool::Pagerduty;
    }
    if body["project_slug"].is_string() && body["triggering_rules"].is_array() {
        return Tool::Sentry;
    }
    Tool::Other
}

/// What `body`, posted to role `role`'s address with `header`s, comes to, and which tool
/// sent it.
///
/// # Errors
///
/// When it's signed wrongly, or unsigned where the server has the tool's secret, or isn't
/// what its tool sends: the tool, and why.
pub fn read(
    role: &str,
    header: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    signing: Signing<'_>,
) -> Result<(Tool, Read), (Tool, Refused)> {
    let json: Value = serde_json::from_slice(body)
        .ok()
        .or_else(|| form_payload(header, body))
        .unwrap_or(Value::Null);
    let tool = tool_of(header, &json);
    if tool != Tool::Other {
        check_signature(tool, header, body, signing).map_err(|refused| (tool, refused))?;
    }
    let read = match tool {
        Tool::Sentry => sentry(role, header, &json),
        Tool::Github => github(role, header, &json),
        Tool::Linear => linear(role, &json),
        Tool::Pagerduty => pagerduty(role, &json),
        Tool::Other => alert(role, body),
    }
    .ok_or((tool, Refused::Unreadable))?;
    Ok((tool, read))
}

/// GitHub's post as a form, its JSON in the `payload` field: what a webhook sends whose
/// content type was left at GitHub's default, `application/x-www-form-urlencoded`. Its
/// signature is of the body as sent, so it's checked as any other's.
fn form_payload(header: &dyn Fn(&str) -> Option<String>, body: &[u8]) -> Option<Value> {
    header("x-github-event")?;
    let (_, payload) = form_urlencoded::parse(body).find(|(name, _)| name == "payload")?;
    serde_json::from_str(&payload).ok()
}

/// Whether `body` is signed by `tool`, where the server has its secret: a post that should be
/// signed and isn't, or is signed with another secret, is refused. A tool whose secret the
/// server doesn't have is taken on its address's secret alone.
fn check_signature(
    tool: Tool,
    header: &dyn Fn(&str) -> Option<String>,
    body: &[u8],
    signing: Signing<'_>,
) -> Result<(), Refused> {
    let Some(secret) = signing.of(tool) else {
        return Ok(());
    };
    let signed = match tool {
        Tool::Github => match header("x-hub-signature-256") {
            // GitHub signs only where its webhook has a secret: one without is the address's
            // alone.
            None => return Ok(()),
            Some(signature) => signature
                .strip_prefix("sha256=")
                .is_some_and(|hex| zirc_proto::verify_hex(secret, body, hex)),
        },
        Tool::Sentry => header("sentry-hook-signature")
            .is_some_and(|hex| zirc_proto::verify_hex(secret, body, &hex)),
        Tool::Linear => {
            header("linear-signature").is_some_and(|hex| zirc_proto::verify_hex(secret, body, &hex))
        }
        // `v1=<hex>`, more than one while PagerDuty rotates its secret.
        Tool::Pagerduty => header("x-pagerduty-signature").is_some_and(|said| {
            said.split(',')
                .filter_map(|one| one.trim().strip_prefix("v1="))
                .any(|hex| zirc_proto::verify_hex(secret, body, hex))
        }),
        Tool::Other => true,
    };
    if signed {
        Ok(())
    } else {
        Err(Refused::Signature)
    }
}

/// `value` as a string, when it's one that says something; a number as its digits.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// What's known of something a tool reports, beside its kind and key.
struct Known {
    summary: String,
    details: Option<String>,
    reference: Option<String>,
    link: Option<String>,
}

/// Where and how often something a tool reports happened, each only where the tool's post
/// says it: nothing here is worked out or guessed.
#[derive(Default)]
struct Happened {
    app: Option<String>,
    count: Option<u64>,
    first_seen: Option<u64>,
    release: Option<String>,
}

/// A report from `tool` to `role` of `kind` about `key`, with what's `known` of it: a link
/// only to an `https://` address.
fn report(role: &str, tool: Tool, kind: Subject, key: &str, known: Known) -> Read {
    report_seen(role, tool, kind, key, known, Happened::default())
}

/// [`report`], with where and how often it was `seen`.
fn report_seen(
    role: &str,
    tool: Tool,
    kind: Subject,
    key: &str,
    known: Known,
    seen: Happened,
) -> Read {
    Read::Report(Box::new(
        JobReport {
            summary: known.summary,
            details: known.details,
            reference: known.reference,
            link: known.link.filter(|link| link.starts_with("https://")),
            tool: Some(tool),
            app: seen.app,
            count: seen.count,
            first_seen: seen.first_seen,
            release: seen.release,
            ..JobReport::new(role, kind, key)
        }
        .tidied(),
    ))
}

/// The unix seconds of a time a tool writes as RFC 3339, `2026-11-25T13:39:02.000000Z`.
fn unix_seconds(value: &Value) -> Option<u64> {
    let time = value.as_str()?.trim().parse::<jiff::Timestamp>().ok()?;
    u64::try_from(time.as_second()).ok()
}

/// A count a tool writes as a number or as its digits, as Sentry's issue does (`"3"`).
fn counted(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

/// Where and how often Sentry says `thing` happened. An issue says its project by name, its
/// count and when it was first seen, and no release. An event (an alert's, an error's, the
/// plugin's) says its release, as a field or among its tags, and its project only as a
/// number, so the name is the one in its own API address
/// (`…/projects/<organisation>/<project>/events/…`); it's one event, so it has no count,
/// and its own time isn't when the issue was first seen.
fn sentry_seen(thing: &Value, project: Option<&str>) -> Happened {
    let in_address = || {
        let url = thing["url"].as_str()?;
        let mut parts = url.split_once("/projects/")?.1.split('/');
        let (_organisation, project) = (parts.next()?, parts.next()?);
        (parts.next() == Some("events") && !project.is_empty()).then(|| project.to_owned())
    };
    let tagged = || {
        thing["tags"].as_array()?.iter().find_map(|tag| {
            (tag[0].as_str() == Some("release"))
                .then(|| text(&tag[1]))
                .flatten()
        })
    };
    Happened {
        app: text(&thing["project"]["name"])
            .or_else(|| project.map(str::to_owned))
            .or_else(in_address),
        count: counted(&thing["count"]),
        first_seen: unix_seconds(&thing["firstSeen"]),
        release: text(&thing["release"]).or_else(tagged),
    }
}

/// What Sentry's error says in a line: `TypeError in web: Cannot read …`, from its type and
/// value where it has them, else its title.
fn sentry_summary(thing: &Value, project: Option<&str>) -> Option<String> {
    let metadata = &thing["metadata"];
    let place = project.map(|p| format!(" in {p}")).unwrap_or_default();
    // Sentry titles an event it can't name `<untitled>`, as its own test sends: that's no
    // title, and its message or exception says more.
    let titled = text(&thing["title"]).filter(|title| title != SENTRY_UNTITLED);
    let exception = &thing["exception"]["values"][0];
    let thrown = match (text(&exception["type"]), text(&exception["value"])) {
        (Some(kind), Some(value)) => Some(format!("{kind}: {value}")),
        (kind, value) => kind.or(value),
    };
    match (text(&metadata["type"]), text(&metadata["value"])) {
        (Some(kind), Some(value)) => Some(format!("{kind}{place}: {value}")),
        _ => titled
            .or_else(|| text(&thing["message"]))
            .or(thrown)
            .map(|title| format!("{title}{place}")),
    }
}

/// What Sentry titles an event it can't name.
const SENTRY_UNTITLED: &str = "<untitled>";

/// Sentry's post: an issue's (created, or resolved), an error's, an event alert's, its
/// integration's installation (a test), or its `WebHooks` plugin's alert.
fn sentry(role: &str, header: &dyn Fn(&str) -> Option<String>, json: &Value) -> Option<Read> {
    let report_of = |thing: &Value, issue: Option<String>, project: Option<&str>| {
        let issue = issue?;
        let known = Known {
            summary: sentry_summary(thing, project)?,
            details: text(&thing["culprit"]).or_else(|| text(&thing["location"])),
            reference: text(&thing["shortId"]),
            link: text(&thing["web_url"])
                .or_else(|| text(&thing["permalink"]))
                .or_else(|| text(&thing["url"])),
        };
        Some(report_seen(
            role,
            Tool::Sentry,
            Subject::Error,
            &format!("sentry:{issue}"),
            known,
            sentry_seen(thing, project),
        ))
    };
    let Some(resource) = header("sentry-hook-resource") else {
        // The WebHooks plugin's alert: the issue's id, and the event.
        let event = &json["event"];
        let mut thing = event.clone();
        thing["culprit"] = json["culprit"].clone();
        thing["web_url"] = json["url"].clone();
        if thing["title"].is_null() {
            thing["title"] = json["message"].clone();
        }
        return report_of(&thing, text(&json["id"]), json["project_slug"].as_str());
    };
    let data = &json["data"];
    match (resource.as_str(), json["action"].as_str()) {
        ("installation", _) => Some(Read::Test),
        ("issue", Some("created" | "unresolved")) => {
            let issue = &data["issue"];
            report_of(issue, text(&issue["id"]), issue["project"]["slug"].as_str())
        }
        ("issue", Some("resolved")) => Some(Read::Ignored),
        ("event_alert", _) => {
            let event = &data["event"];
            report_of(event, text(&event["issue_id"]), None)
        }
        ("error", Some("created")) => {
            let error = &data["error"];
            report_of(error, text(&error["issue_id"]), None)
        }
        _ if json.is_object() => Some(Read::Ignored),
        _ => None,
    }
}

/// GitHub's post: an issue, a pull request, a review or a Dependabot alert, or its ping.
fn github(role: &str, header: &dyn Fn(&str) -> Option<String>, json: &Value) -> Option<Read> {
    let event = header("x-github-event")?;
    if !json.is_object() {
        return None;
    }
    let repository = text(&json["repository"]["full_name"]);
    match event.as_str() {
        "ping" => Some(Read::Test),
        GITHUB_ISSUES => github_issue(role, json, repository),
        GITHUB_PULL_REQUEST => github_pull_request(role, json, repository.as_deref()),
        GITHUB_REVIEW | GITHUB_REVIEW_COMMENT => {
            github_review(role, &event, json, repository.as_deref())
        }
        GITHUB_ALERT => github_alert(role, json, repository.as_deref()),
        _ => Some(Read::Ignored),
    }
}

/// GitHub's issue opened or reopened, or one closed.
fn github_issue(role: &str, json: &Value, repository: Option<String>) -> Option<Read> {
    let issue = &json["issue"];
    let number = text(&issue["number"])?;
    let key = format!("github:{}#{number}", repository.as_deref().unwrap_or(""));
    match json["action"].as_str() {
        Some("opened" | "reopened") => {
            let by = text(&issue["user"]["login"]).map(|login| format!("opened by {login}"));
            let details = match (by, repository) {
                (Some(by), Some(repository)) => Some(format!("{by} in {repository}")),
                (by, repository) => by.or(repository),
            };
            let known = Known {
                summary: text(&issue["title"])?,
                details,
                reference: Some(format!("#{number}")),
                link: text(&issue["html_url"]),
            };
            Some(report(role, Tool::Github, Subject::Issue, &key, known))
        }
        _ => Some(Read::Ignored),
    }
}

/// What GitHub's pull request `number` in `repository` is kept by: `github:zirc/server#57`,
/// as its issues are, GitHub numbering both alike.
fn github_key(repository: Option<&str>, number: &str) -> String {
    format!("github:{}#{number}", repository.unwrap_or(""))
}

/// Whether GitHub's `login` is a bot that updates dependencies: Dependabot's, or
/// Renovate's, hosted (`renovate[bot]`) or run by a team as a user of its own (`renovate-bot`).
fn updates_dependencies(login: &str) -> bool {
    let login = login.to_ascii_lowercase();
    login.starts_with("dependabot") || login.starts_with("renovate")
}

/// What a pull request's details say: `changes by Codertocat in Codertocat/Hello-World`, its
/// branch and author and where.
fn pull_request_details(pull: &Value, repository: Option<&str>) -> Option<String> {
    let branch = text(&pull["head"]["ref"]);
    let by = text(&pull["user"]["login"]).map(|login| format!("by {login}"));
    let place = repository.map(|repository| format!("in {repository}"));
    let said: Vec<String> = [branch, by, place].into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// GitHub's pull request event: one opened, pushed to, reopened or ready for review is a pull
/// request to review, or from Dependabot or Renovate, a dependency update; a draft waits until
/// it's ready (the user's choices, 28 Nov 2026). One closed, merged or not, resolves its items.
fn github_pull_request(role: &str, json: &Value, repository: Option<&str>) -> Option<Read> {
    let pull = &json["pull_request"];
    let number = text(&pull["number"]).or_else(|| text(&json["number"]))?;
    let key = github_key(repository, &number);
    match json["action"].as_str() {
        Some("opened" | "synchronize" | "reopened" | "ready_for_review") => {
            if pull["draft"].as_bool() == Some(true) {
                return Some(Read::Ignored);
            }
            let bot =
                text(&pull["user"]["login"]).is_some_and(|login| updates_dependencies(&login));
            let kind = if bot {
                Subject::Dependency
            } else {
                Subject::PullRequest
            };
            let known = Known {
                summary: text(&pull["title"])?,
                details: pull_request_details(pull, repository),
                reference: Some(format!("#{number}")),
                link: text(&pull["html_url"]),
            };
            Some(report(role, Tool::Github, kind, &key, known))
        }
        _ => Some(Read::Ignored),
    }
}

/// GitHub's review, or review comment, on a pull request: one submitted, or a comment made,
/// is a review of the pull request, all of them one item until its holder says it's done.
fn github_review(role: &str, event: &str, json: &Value, repository: Option<&str>) -> Option<Read> {
    let (thing, action) = match event {
        GITHUB_REVIEW => (&json["review"], "submitted"),
        _ => (&json["comment"], "created"),
    };
    if json["action"].as_str() != Some(action) {
        return Some(Read::Ignored);
    }
    let pull = &json["pull_request"];
    let number = text(&pull["number"])?;
    let who = text(&thing["user"]["login"]);
    let did = match (event, thing["state"].as_str()) {
        (GITHUB_REVIEW, Some("approved")) => "approved it".to_owned(),
        (GITHUB_REVIEW, Some("changes_requested")) => "asked for changes".to_owned(),
        (GITHUB_REVIEW, _) => "reviewed it".to_owned(),
        _ => text(&thing["path"]).map_or_else(
            || "commented".to_owned(),
            |path| format!("commented on {path}"),
        ),
    };
    let place = repository
        .map(|repository| format!(" in {repository}"))
        .unwrap_or_default();
    let known = Known {
        summary: text(&pull["title"])?,
        details: who.map(|who| format!("{who} {did}{place}")),
        reference: Some(format!("#{number}")),
        link: text(&thing["html_url"]).or_else(|| text(&pull["html_url"])),
    };
    Some(report(
        role,
        Tool::Github,
        Subject::Review,
        &github_key(repository, &number),
        known,
    ))
}

/// GitHub's Dependabot alert: one created or reopened is a dependency's advisory to act on;
/// one fixed or dismissed resolves it.
fn github_alert(role: &str, json: &Value, repository: Option<&str>) -> Option<Read> {
    let alert = &json["alert"];
    let number = text(&alert["number"])?;
    let key = format!("github:{}/dependabot/{number}", repository.unwrap_or(""));
    match json["action"].as_str() {
        Some("created" | "reopened" | "auto_reopened" | "reintroduced") => {
            let advisory = &alert["security_advisory"];
            // `semver (medium severity) in wolfy1339/pika-pack`.
            let severity = text(&advisory["severity"])
                .map(|severity| format!(" ({severity} severity)"))
                .unwrap_or_default();
            let place = repository
                .map(|repository| format!(" in {repository}"))
                .unwrap_or_default();
            let details = text(&alert["dependency"]["package"]["name"])
                .map(|package| format!("{package}{severity}{place}"));
            let known = Known {
                summary: text(&advisory["summary"])?,
                details,
                reference: None,
                link: text(&alert["html_url"]),
            };
            Some(report(role, Tool::Github, Subject::Dependency, &key, known))
        }
        _ => Some(Read::Ignored),
    }
}

/// Linear's post: an issue created, one completed, cancelled or removed.
fn linear(role: &str, json: &Value) -> Option<Read> {
    if !json.is_object() {
        return None;
    }
    if json["type"].as_str() != Some("Issue") {
        return Some(Read::Ignored);
    }
    let data = &json["data"];
    let key = format!("linear:{}", text(&data["id"])?);
    match json["action"].as_str() {
        Some("create") => {
            let known = Known {
                summary: text(&data["title"])?,
                details: text(&data["team"]["name"]),
                reference: text(&data["identifier"]),
                link: text(&data["url"]).or_else(|| text(&json["url"])),
            };
            Some(report(role, Tool::Linear, Subject::Issue, &key, known))
        }
        _ => Some(Read::Ignored),
    }
}

/// `PagerDuty`'s post: an incident triggered or resolved, or its ping.
fn pagerduty(role: &str, json: &Value) -> Option<Read> {
    let event = &json["event"];
    let data = &event["data"];
    match event["event_type"].as_str()? {
        "pagey.ping" => Some(Read::Test),
        "incident.triggered" => {
            let service = text(&data["service"]["summary"]);
            let urgency = text(&data["urgency"]).map(|u| format!("{u} urgency"));
            let details = [service, urgency].into_iter().flatten().collect::<Vec<_>>();
            let known = Known {
                summary: text(&data["title"])?,
                details: (!details.is_empty()).then(|| details.join(" · ")),
                reference: text(&data["number"]).map(|n| format!("#{n}")),
                link: text(&data["html_url"]),
            };
            let key = format!("pagerduty:{}", text(&data["id"])?);
            // Its service and when it was made; it counts nothing and knows no release.
            let seen = Happened {
                app: text(&data["service"]["summary"]),
                first_seen: unix_seconds(&data["created_at"]),
                ..Happened::default()
            };
            Some(report_seen(
                role,
                Tool::Pagerduty,
                Subject::Incident,
                &key,
                known,
                seen,
            ))
        }
        _ => Some(Read::Ignored),
    }
}

/// An unknown tool's post, as an alert ([`Subject::Alert`]): its text without control
/// characters but its lines, cut at [`MAX_MESSAGE`] characters, its first line what it's
/// about and its key, so the same alert again is the same item, and the rest its details.
/// Nothing, when it says nothing.
fn alert(role: &str, body: &[u8]) -> Option<Read> {
    let text: String = String::from_utf8_lossy(body)
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    let text = zirc_proto::clip(text.trim(), MAX_MESSAGE);
    let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
    let first = first.trim();
    if first.is_empty() {
        return None;
    }
    let rest = rest.trim();
    let known = Known {
        summary: first.to_owned(),
        details: (!rest.is_empty()).then(|| rest.to_owned()),
        reference: None,
        link: None,
    };
    Some(report(role, Tool::Other, Subject::Alert, first, known))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "k7Qp2vXe9LmR0aBcDeFgHiJk";

    fn post(
        headers: &[(&str, &str)],
        body: &[u8],
        tools: &BTreeMap<Tool, String>,
    ) -> Result<(Tool, Read), Refused> {
        let headers: Vec<(String, String)> = headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let header = move |name: &str| {
            headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        };
        read(
            "oncall",
            &header,
            body,
            Signing {
                address: SECRET,
                tools,
            },
        )
        .map_err(|(_, refused)| refused)
    }

    fn sign(secret: &str, body: &[u8]) -> String {
        zirc_proto::sign_hex(secret, body)
    }

    fn reported(result: Result<(Tool, Read), Refused>) -> JobReport {
        match result {
            Ok((_, Read::Report(report))) => *report,
            other => panic!("not a report: {other:?}"),
        }
    }

    const SENTRY_ISSUE: &[u8] = include_bytes!("testdata/sentry_issue_created.json");

    #[test]
    fn a_sentry_issue_is_an_error_keyed_by_the_issue() {
        let report = reported(post(
            &[("sentry-hook-resource", "issue")],
            SENTRY_ISSUE,
            &BTreeMap::new(),
        ));
        assert_eq!(report.kind, Subject::Error);
        assert_eq!(report.tool, Some(Tool::Sentry));
        assert_eq!(report.key, "sentry:4821007");
        assert_eq!(
            report.summary,
            "TypeError in web: Cannot read properties of undefined (reading 'slug')"
        );
        assert_eq!(
            report.details.as_deref(),
            Some("web/src/app/orgs/[slug]/page.tsx in OrgPage")
        );
        assert_eq!(report.reference.as_deref(), Some("WEB-7"));
        assert_eq!(
            report.link.as_deref(),
            Some("https://zirc.sentry.io/organizations/zirc/issues/4821007/")
        );
        assert_eq!(
            report.words(),
            "Sentry: TypeError in web: Cannot read properties of undefined (reading 'slug')"
        );
    }

    #[test]
    fn sentry_says_where_and_how_often_only_as_far_as_each_post_does() {
        let none = BTreeMap::new();
        let seen = |report: &JobReport| {
            (
                report.app.clone(),
                report.count,
                report.first_seen,
                report.release.clone(),
            )
        };
        let issue = reported(post(
            &[("sentry-hook-resource", "issue")],
            SENTRY_ISSUE,
            &none,
        ));
        // 2026-11-25T13:39:02Z, and its count, which Sentry writes as a string.
        assert_eq!(
            seen(&issue),
            (Some("web".into()), Some(3), Some(1_795_613_942), None)
        );
        let alert = reported(post(
            &[("sentry-hook-resource", "event_alert")],
            include_bytes!("testdata/sentry_event_alert.json"),
            &none,
        ));
        let released = Some("0.1.75".to_owned());
        assert_eq!(seen(&alert), (Some("web".into()), None, None, released));
        // Its release is null, and among its tags.
        let error = reported(post(
            &[("sentry-hook-resource", "error")],
            include_bytes!("testdata/sentry_error.json"),
            &none,
        ));
        let tagged = Some("zircd@0.1.76".to_owned());
        assert_eq!(seen(&error), (Some("zircd".into()), None, None, tagged));
        // Sentry's own test event says none of it.
        let untitled = reported(post(
            &[("sentry-hook-resource", "event_alert")],
            include_bytes!("testdata/sentry_event_alert_untitled.json"),
            &none,
        ));
        assert_eq!(seen(&untitled), (None, None, None, None));
    }

    #[test]
    fn every_way_sentry_says_one_issue_is_the_same_item() {
        let none = BTreeMap::new();
        let issue = reported(post(
            &[("sentry-hook-resource", "issue")],
            SENTRY_ISSUE,
            &none,
        ));
        let alert = reported(post(
            &[("sentry-hook-resource", "event_alert")],
            include_bytes!("testdata/sentry_event_alert.json"),
            &none,
        ));
        let plugin = reported(post(
            &[("user-agent", "sentry-plugins/0.1")],
            include_bytes!("testdata/sentry_plugin.json"),
            &none,
        ));
        assert_eq!(issue.id(), alert.id());
        assert_eq!(issue.id(), plugin.id());
        assert_eq!(plugin.summary, issue.summary);
        let error = reported(post(
            &[("sentry-hook-resource", "error")],
            include_bytes!("testdata/sentry_error.json"),
            &none,
        ));
        assert_eq!(error.summary, "zircd panicked in history::replay");
        assert_eq!(error.key, "sentry:4821011");
        assert_eq!(
            post(
                &[("sentry-hook-resource", "issue")],
                include_bytes!("testdata/sentry_issue_resolved.json"),
                &none
            ),
            Ok((Tool::Sentry, Read::Ignored))
        );
        assert_eq!(
            post(
                &[("sentry-hook-resource", "installation")],
                b"{\"action\":\"created\"}",
                &none
            ),
            Ok((Tool::Sentry, Read::Test))
        );
        assert_eq!(
            post(
                &[("sentry-hook-resource", "comment")],
                b"{\"action\":\"created\"}",
                &none
            ),
            Ok((Tool::Sentry, Read::Ignored))
        );
    }

    #[test]
    fn sentrys_untitled_test_event_is_said_by_its_message() {
        let none = BTreeMap::new();
        let report = reported(post(
            &[("sentry-hook-resource", "event_alert")],
            include_bytes!("testdata/sentry_event_alert_untitled.json"),
            &none,
        ));
        assert_eq!(report.summary, "This is an example Next.js exception");
        let mut bare: Value =
            serde_json::from_slice(include_bytes!("testdata/sentry_event_alert_untitled.json"))
                .unwrap();
        bare["data"]["event"]["message"] = Value::Null;
        let report = reported(post(
            &[("sentry-hook-resource", "event_alert")],
            &serde_json::to_vec(&bare).unwrap(),
            &none,
        ));
        assert_eq!(
            report.summary,
            "TypeError: Object [object Object] has no method 'updateFrom'"
        );
    }

    #[test]
    fn sentry_is_checked_once_the_server_has_its_client_secret() {
        let tools = BTreeMap::from([(Tool::Sentry, "sentry-client-secret".to_owned())]);
        let good = sign("sentry-client-secret", SENTRY_ISSUE);
        assert!(
            post(
                &[
                    ("sentry-hook-resource", "issue"),
                    ("sentry-hook-signature", &good)
                ],
                SENTRY_ISSUE,
                &tools
            )
            .is_ok()
        );
        let bad = sign("another", SENTRY_ISSUE);
        assert_eq!(
            post(
                &[
                    ("sentry-hook-resource", "issue"),
                    ("sentry-hook-signature", &bad)
                ],
                SENTRY_ISSUE,
                &tools
            ),
            Err(Refused::Signature)
        );
        assert_eq!(
            post(&[("sentry-hook-resource", "issue")], SENTRY_ISSUE, &tools),
            Err(Refused::Signature)
        );
        // Without it, a signature can't be checked, and the address's secret admits it.
        assert!(
            post(
                &[
                    ("sentry-hook-resource", "issue"),
                    ("sentry-hook-signature", &bad)
                ],
                SENTRY_ISSUE,
                &BTreeMap::new()
            )
            .is_ok()
        );
    }

    const GITHUB_ISSUE: &[u8] = include_bytes!("testdata/github_issues_opened.json");

    #[test]
    fn a_github_issue_opened_is_a_new_issue_signed_with_the_address() {
        let none = BTreeMap::new();
        let signature = format!("sha256={}", sign(SECRET, GITHUB_ISSUE));
        let report = reported(post(
            &[
                ("x-github-event", "issues"),
                ("x-hub-signature-256", &signature),
            ],
            GITHUB_ISSUE,
            &none,
        ));
        assert_eq!(report.kind, Subject::Issue);
        assert_eq!(report.key, "github:zirc/server#412");
        assert_eq!(
            report.summary,
            "Reconnect drops history on iPad after sleep"
        );
        assert_eq!(
            report.details.as_deref(),
            Some("opened by example-customer in zirc/server")
        );
        assert_eq!(report.reference.as_deref(), Some("#412"));
        assert_eq!(
            report.link.as_deref(),
            Some("https://github.com/zirc/server/issues/412")
        );
        // Signed with another secret: refused. Unsigned: the address's secret admits it.
        let wrong = format!("sha256={}", sign("guess", GITHUB_ISSUE));
        assert_eq!(
            post(
                &[
                    ("x-github-event", "issues"),
                    ("x-hub-signature-256", &wrong)
                ],
                GITHUB_ISSUE,
                &none
            ),
            Err(Refused::Signature)
        );
        assert!(post(&[("x-github-event", "issues")], GITHUB_ISSUE, &none).is_ok());
    }

    #[test]
    fn a_github_issue_posted_as_a_form_is_read_as_its_json() {
        let none = BTreeMap::new();
        // As GitHub sends one whose content type was left at its default.
        let form: String = form_urlencoded::Serializer::new(String::new())
            .append_pair("payload", &String::from_utf8_lossy(GITHUB_ISSUE))
            .finish();
        // Signed over the form as sent, not over the JSON in it.
        let signature = format!("sha256={}", sign(SECRET, form.as_bytes()));
        let headers = [
            ("x-github-event", "issues"),
            ("x-hub-signature-256", signature.as_str()),
        ];
        let report = reported(post(&headers, form.as_bytes(), &none));
        assert_eq!(report.kind, Subject::Issue);
        assert_eq!(report.key, "github:zirc/server#412");
        let over_json = format!("sha256={}", sign(SECRET, GITHUB_ISSUE));
        assert_eq!(
            post(
                &[
                    ("x-github-event", "issues"),
                    ("x-hub-signature-256", &over_json)
                ],
                form.as_bytes(),
                &none
            ),
            Err(Refused::Signature)
        );
        // A form without a payload, or from no tool that sends one, is no more readable.
        assert_eq!(
            post(&[("x-github-event", "issues")], b"other=1", &none),
            Err(Refused::Unreadable)
        );
        let ping = form_urlencoded::Serializer::new(String::new())
            .append_pair(
                "payload",
                &String::from_utf8_lossy(include_bytes!("testdata/github_ping.json")),
            )
            .finish();
        assert_eq!(
            post(&[("x-github-event", "ping")], ping.as_bytes(), &none),
            Ok((Tool::Github, Read::Test))
        );
    }

    #[test]
    fn githubs_ping_is_a_test_and_a_closed_issue_resolves_it() {
        let none = BTreeMap::new();
        assert_eq!(
            post(
                &[("x-github-event", "ping")],
                include_bytes!("testdata/github_ping.json"),
                &none
            ),
            Ok((Tool::Github, Read::Test))
        );
        assert_eq!(
            post(&[("x-github-event", "push")], b"{}", &none),
            Ok((Tool::Github, Read::Ignored))
        );
        let closed = String::from_utf8_lossy(GITHUB_ISSUE).replace("\"opened\"", "\"closed\"");
        assert_eq!(
            post(&[("x-github-event", "issues")], closed.as_bytes(), &none),
            Ok((Tool::Github, Read::Ignored))
        );
    }

    // GitHub's own recorded deliveries, from octokit/webhooks' payload examples (MIT).
    const PULL_OPENED: &[u8] = include_bytes!("testdata/github_pull_request_opened.json");

    fn github(event: &str, body: &[u8]) -> Result<(Tool, Read), Refused> {
        post(&[("x-github-event", event)], body, &BTreeMap::new())
    }

    /// `body` with its pull request's `field` set to `value`.
    fn with_pull(body: &[u8], field: &str, value: Value) -> Vec<u8> {
        let mut json: Value = serde_json::from_slice(body).unwrap();
        json["pull_request"][field] = value;
        serde_json::to_vec(&json).unwrap()
    }

    #[test]
    fn a_pull_request_opened_is_one_to_review_keyed_as_its_issue_would_be() {
        let report = reported(github("pull_request", PULL_OPENED));
        assert_eq!(report.kind, Subject::PullRequest);
        assert_eq!(report.tool, Some(Tool::Github));
        assert_eq!(report.key, "github:Codertocat/Hello-World#2");
        assert_eq!(report.summary, "Update the README with new information.");
        assert_eq!(
            report.details.as_deref(),
            Some("changes by Codertocat in Codertocat/Hello-World")
        );
        assert_eq!(report.reference.as_deref(), Some("#2"));
        assert_eq!(
            report.link.as_deref(),
            Some("https://github.com/Codertocat/Hello-World/pull/2")
        );
        assert_eq!(
            report.words(),
            "GitHub: Update the README with new information."
        );
        // Pushed to, reopened or made ready: the same item, which counts rather than wakes
        // while it's open.
        for (action, file) in [
            (
                "synchronize",
                &include_bytes!("testdata/github_pull_request_synchronize.json")[..],
            ),
            (
                "ready_for_review",
                include_bytes!("testdata/github_pull_request_ready_for_review.json"),
            ),
        ] {
            let again = reported(github("pull_request", file));
            assert_eq!(again.id(), report.id(), "{action}");
        }
        let reopened = String::from_utf8_lossy(PULL_OPENED).replace("\"opened\"", "\"reopened\"");
        assert_eq!(
            reported(github("pull_request", reopened.as_bytes())).id(),
            report.id()
        );
    }

    #[test]
    fn a_draft_waits_and_other_actions_wake_nobody() {
        let draft = with_pull(PULL_OPENED, "draft", Value::Bool(true));
        assert_eq!(
            github("pull_request", &draft),
            Ok((Tool::Github, Read::Ignored))
        );
        let labeled = String::from_utf8_lossy(PULL_OPENED).replace("\"opened\"", "\"labeled\"");
        assert_eq!(
            github("pull_request", labeled.as_bytes()),
            Ok((Tool::Github, Read::Ignored))
        );
    }

    #[test]
    fn a_pull_request_closed_resolves_it_its_review_and_its_update() {
        assert_eq!(
            github(
                "pull_request",
                include_bytes!("testdata/github_pull_request_closed.json")
            ),
            Ok((Tool::Github, Read::Ignored))
        );
    }

    #[test]
    fn dependabots_and_renovates_pull_requests_are_dependency_updates() {
        for login in ["dependabot[bot]", "renovate[bot]", "renovate-bot"] {
            let body = with_pull(
                PULL_OPENED,
                "user",
                serde_json::json!({"login": login, "type": "Bot"}),
            );
            let report = reported(github("pull_request", &body));
            assert_eq!(report.kind, Subject::Dependency, "{login}");
            assert_eq!(report.key, "github:Codertocat/Hello-World#2");
        }
    }

    #[test]
    fn a_review_and_a_review_comment_are_one_review_of_the_pull_request() {
        let review = reported(github(
            "pull_request_review",
            include_bytes!("testdata/github_pull_request_review_submitted.json"),
        ));
        assert_eq!(review.kind, Subject::Review);
        assert_eq!(review.key, "github:Codertocat/Hello-World#2");
        assert_eq!(review.summary, "Update the README with new information.");
        assert_eq!(
            review.details.as_deref(),
            Some("Codertocat reviewed it in Codertocat/Hello-World")
        );
        assert_eq!(
            review.link.as_deref(),
            Some("https://github.com/Codertocat/Hello-World/pull/2#pullrequestreview-237895671")
        );
        let comment = reported(github(
            "pull_request_review_comment",
            include_bytes!("testdata/github_pull_request_review_comment_created.json"),
        ));
        assert_eq!(comment.id(), review.id());
        assert_eq!(
            comment.details.as_deref(),
            Some("Codertocat commented on README.md in Codertocat/Hello-World")
        );
        // Its item isn't the pull request's own.
        assert_ne!(
            review.id(),
            reported(github("pull_request", PULL_OPENED)).id()
        );
        let edited = String::from_utf8_lossy(include_bytes!(
            "testdata/github_pull_request_review_comment_created.json"
        ))
        .replace("\"created\"", "\"edited\"");
        assert_eq!(
            github("pull_request_review_comment", edited.as_bytes()),
            Ok((Tool::Github, Read::Ignored))
        );
    }

    #[test]
    fn a_dependabot_alert_is_a_dependency_update_until_fixed() {
        let alert = reported(github(
            "dependabot_alert",
            include_bytes!("testdata/github_dependabot_alert_created.json"),
        ));
        assert_eq!(alert.kind, Subject::Dependency);
        assert_eq!(alert.key, "github:wolfy1339/pika-pack/dependabot/20");
        assert_eq!(
            alert.summary,
            "semver vulnerable to Regular Expression Denial of Service"
        );
        assert_eq!(
            alert.details.as_deref(),
            Some("semver (medium severity) in wolfy1339/pika-pack")
        );
        assert_eq!(
            alert.link.as_deref(),
            Some("https://github.com/wolfy1339/pika-pack/security/dependabot/20")
        );
        assert_eq!(
            github(
                "dependabot_alert",
                include_bytes!("testdata/github_dependabot_alert_fixed.json")
            ),
            Ok((Tool::Github, Read::Ignored))
        );
    }

    #[test]
    fn a_linear_issue_created_is_a_new_issue_and_done_resolves_it() {
        let body = include_bytes!("testdata/linear_issue_create.json");
        let tools = BTreeMap::from([(Tool::Linear, "lin_wh_example".to_owned())]);
        let signature = sign("lin_wh_example", body);
        let report = reported(post(
            &[("linear-event", "Issue"), ("linear-signature", &signature)],
            body,
            &tools,
        ));
        assert_eq!(report.kind, Subject::Issue);
        assert_eq!(report.key, "linear:7a1b2c3d-0000-4000-8000-000000000012");
        assert_eq!(
            report.summary,
            "Invites to a deleted organisation answer 500"
        );
        assert_eq!(report.reference.as_deref(), Some("ENG-12"));
        assert_eq!(report.details.as_deref(), Some("Engineering"));
        assert_eq!(
            post(&[("linear-event", "Issue")], body, &tools),
            Err(Refused::Signature)
        );
        let done = include_bytes!("testdata/linear_issue_done.json");
        assert_eq!(
            post(&[("linear-event", "Issue")], done, &BTreeMap::new()),
            Ok((Tool::Linear, Read::Ignored))
        );
        assert_eq!(
            post(
                &[("linear-event", "Comment")],
                b"{\"type\":\"Comment\",\"action\":\"create\"}",
                &BTreeMap::new()
            ),
            Ok((Tool::Linear, Read::Ignored))
        );
    }

    #[test]
    fn a_pagerduty_incident_triggered_is_an_incident_until_resolved() {
        let body = include_bytes!("testdata/pagerduty_incident_triggered.json");
        let tools = BTreeMap::from([(Tool::Pagerduty, "pd-signing".to_owned())]);
        // PagerDuty sends more than one while it rotates: any of them will do.
        let signature = format!("v1=00ff, v1={}", sign("pd-signing", body));
        let report = reported(post(&[("x-pagerduty-signature", &signature)], body, &tools));
        assert_eq!(report.kind, Subject::Incident);
        assert_eq!(report.key, "pagerduty:Q0EXAMPLE0001");
        assert_eq!(report.summary, "API latency p99 over 2 s");
        assert_eq!(
            report.details.as_deref(),
            Some("zirc.dev web · high urgency")
        );
        assert_eq!(report.reference.as_deref(), Some("#3"));
        assert_eq!(
            report.link.as_deref(),
            Some("https://zirc.pagerduty.com/incidents/Q0EXAMPLE0001")
        );
        assert_eq!(
            post(&[("x-pagerduty-signature", "v1=00ff")], body, &tools),
            Err(Refused::Signature)
        );
        // Known by its body, too.
        let none = BTreeMap::new();
        assert_eq!(
            post(
                &[],
                include_bytes!("testdata/pagerduty_incident_resolved.json"),
                &none
            ),
            Ok((Tool::Pagerduty, Read::Ignored))
        );
        assert_eq!(
            post(&[], include_bytes!("testdata/pagerduty_ping.json"), &none),
            Ok((Tool::Pagerduty, Read::Test))
        );
    }

    #[test]
    fn pagerduty_says_its_service_and_when_the_incident_was_made() {
        let body = include_bytes!("testdata/pagerduty_incident_triggered.json");
        let report = reported(post(&[], body, &BTreeMap::new()));
        assert_eq!(report.app.as_deref(), Some("zirc.dev web"));
        // 2026-11-25T14:20:00Z.
        assert_eq!(report.first_seen, Some(1_795_616_400));
        assert_eq!((report.count, report.release), (None, None));
    }

    #[test]
    fn anything_else_is_an_alert_keyed_by_its_first_line() {
        let none = BTreeMap::new();
        let Ok((tool, Read::Report(report))) = post(
            &[],
            b"backup job nightly-db finished with warnings\n\x1b[0mtwo tables skipped",
            &none,
        ) else {
            panic!("an alert");
        };
        assert_eq!(
            (tool, report.kind, report.tool),
            (Tool::Other, Subject::Alert, Some(Tool::Other))
        );
        assert_eq!(report.key, "backup job nightly-db finished with warnings");
        assert_eq!(report.summary, report.key);
        assert_eq!(report.details.as_deref(), Some("[0mtwo tables skipped"));
        let long = "x".repeat(MAX_MESSAGE * 2);
        let Ok((_, Read::Report(cut))) = post(&[], long.as_bytes(), &none) else {
            panic!("an alert");
        };
        assert!(cut.summary.ends_with('…'), "{}", cut.summary);
        assert_eq!(post(&[], b"  \n ", &none), Err(Refused::Unreadable));
    }

    #[test]
    fn what_a_known_tool_sends_must_be_what_it_sends() {
        let none = BTreeMap::new();
        assert_eq!(
            post(&[("x-github-event", "issues")], b"not json", &none),
            Err(Refused::Unreadable)
        );
        assert_eq!(
            post(
                &[("x-github-event", "issues")],
                b"{\"action\":\"opened\"}",
                &none
            ),
            Err(Refused::Unreadable)
        );
    }
}
