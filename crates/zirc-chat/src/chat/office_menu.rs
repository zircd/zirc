//! The menu under the office's name, `Zirc ▾`: the office's pages, then the offices to
//! switch to (the user's choice, 1 Dec 2026: Insights, Playbook and Jobs leave the sidebar's
//! foot for this menu, "takes up too much space for something that on mobile just opens a
//! browser"). Every app draws it as this says, its order and words alike; what only its host
//! knows (zirc.dev's All offices and New office, a phone's Add office) follows these items.

use serde::Serialize;
use ts_rs::TS;

use super::words::labels::SWITCH_ORGANISATION;

/// Another office the person is in, as the host knows it: to switch to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuOffice {
    /// Its short name, `fjord`: what its address and a phone's switch take.
    pub org: String,
    /// Its name as people read it: `Fjord Works`.
    pub name: String,
    /// Whether something there is unread, which its item says by a bold name or a plain dot,
    /// never a number (the user's rule, 30 Nov 2026: no counts on offices).
    pub unread: bool,
}

/// Which part of the menu an item is in: apps draw a rule between the parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum OfficeMenuGroup {
    /// One of the office's own pages: Insights, Playbook, Jobs.
    Page,
    /// Another office, to switch to.
    Office,
}

/// An item of the office's menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeMenuItem {
    /// What tells it from the others: `insights`, `office:fjord`.
    pub id: String,
    /// Which part it's in.
    pub group: OfficeMenuGroup,
    /// What it says: `Insights`, `Fjord Works`.
    pub title: String,
    /// Its mark by name, a page's (`chart`, `book`, `case`); none for an office.
    pub icon: Option<String>,
    /// Plain at its end: a page's count, where it has one; never an office's.
    pub count: Option<String>,
    /// For an office, whether something there is unread: a bold name or a plain dot.
    pub unread: bool,
    /// The web app's address it opens, under the person's zirc.dev: `/office/zirc/insights`.
    /// A phone opens it in the browser, the web as a page of its own.
    pub path: String,
    /// For an office, its short name: a phone switches to it in the app, never by address.
    pub office: Option<String>,
    /// What a screen reader says of it: `Insights`, `Fjord Works, unread, switch office`.
    pub spoken: String,
}

/// The menu under the office's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OfficeMenu {
    /// What its button says to a screen reader: `Zirc, switch office`.
    pub label: String,
    /// Its items in order: the office's pages, then the other offices.
    pub items: Vec<OfficeMenuItem>,
}

/// The menu under the office `org`'s name, `name`: its pages
/// ([`zirc_proto::profile::OFFICE_PAGES`]), then `others` in the order given.
#[must_use]
pub fn office_menu(name: &str, org: &str, others: &[MenuOffice]) -> OfficeMenu {
    let switch = SWITCH_ORGANISATION.to_lowercase();
    let pages = zirc_proto::profile::OFFICE_PAGES
        .iter()
        .map(|page| OfficeMenuItem {
            id: page.id.to_owned(),
            group: OfficeMenuGroup::Page,
            title: page.title.to_owned(),
            icon: Some(page.icon.to_owned()),
            count: None,
            unread: false,
            path: zirc_proto::profile::office_page_of(org, page),
            office: None,
            spoken: page.title.to_owned(),
        });
    let offices = others.iter().map(|other| OfficeMenuItem {
        id: format!("office:{}", other.org),
        group: OfficeMenuGroup::Office,
        title: other.name.clone(),
        icon: None,
        count: None,
        unread: other.unread,
        path: zirc_proto::profile::office_page_path(&other.org),
        office: Some(other.org.clone()),
        spoken: [
            Some(other.name.as_str()),
            other.unread.then_some(super::activity::UNREAD),
            Some(&switch),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", "),
    });
    OfficeMenu {
        label: format!("{name}, {switch}"),
        items: pages.chain(offices).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offices_pages_lead_then_the_offices_to_switch_to() {
        let others = [MenuOffice {
            org: "fjord".into(),
            name: "Fjord Works".into(),
            unread: true,
        }];
        let menu = office_menu("Zirc", "zirc", &others);
        assert_eq!(
            menu.label,
            format!("Zirc, {}", SWITCH_ORGANISATION.to_lowercase())
        );
        let ids: Vec<&str> = menu.items.iter().map(|item| item.id.as_str()).collect();
        let pages: Vec<&str> = zirc_proto::profile::OFFICE_PAGES
            .iter()
            .map(|page| page.id)
            .collect();
        assert_eq!(ids[..pages.len()], pages[..]);
        assert_eq!(ids[pages.len()..], ["office:fjord"]);
        // A page by its own address and mark; an office by its own, switched to in an app.
        let first = &menu.items[0];
        assert_eq!(first.group, OfficeMenuGroup::Page);
        assert_eq!(
            first.path,
            zirc_proto::profile::office_page_of("zirc", &zirc_proto::profile::OFFICE_PAGES[0])
        );
        let fjord = menu.items.last().expect("the other office");
        assert_eq!(
            (fjord.group, fjord.office.as_deref(), fjord.path.as_str()),
            (
                OfficeMenuGroup::Office,
                Some("fjord"),
                zirc_proto::profile::office_page_path("fjord").as_str()
            )
        );
        // Unread by a word, never a number.
        assert!(fjord.unread && fjord.count.is_none());
        assert!(
            fjord.spoken.starts_with("Fjord Works, unread"),
            "{}",
            fjord.spoken
        );
    }

    #[test]
    fn alone_in_its_office_the_menu_holds_its_pages_alone() {
        let menu = office_menu("Zirc", "zirc", &[]);
        assert!(
            menu.items
                .iter()
                .all(|item| item.group == OfficeMenuGroup::Page)
        );
        assert_eq!(menu.items.len(), zirc_proto::profile::OFFICE_PAGES.len());
    }
}
