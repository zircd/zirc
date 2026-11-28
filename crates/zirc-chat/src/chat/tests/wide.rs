//! The sidebar at desktop width ([`Chat::wide_sidebar`]), the Mac's and the web chat's.

use super::office::{office, utc};
use super::*;

#[test]
fn the_wide_sidebar_is_the_office_and_activity_then_rooms_people_and_coworkers() {
    let scene = office();
    let office = scene.office(utc());
    let wide = scene.wide_sidebar(&office);
    // The places atop it, the Office counting what works, as its header does.
    assert_eq!(
        wide.places
            .iter()
            .map(|place| (place.kind, place.title.as_str()))
            .collect::<Vec<_>>(),
        [
            (PlaceKind::Office, "Office"),
            (PlaceKind::Activity, "Activity")
        ]
    );
    assert_eq!(wide.places[0].count, office.working);
    // The rooms, then the phones' Messages page: people, then coworkers (board 4, the user's
    // choice, 28 Nov 2026).
    assert_eq!(
        wide.rooms,
        scene.sidebar_list(&ListOptions {
            tab: Some(SidebarSection::Channels)
        })
    );
    assert_eq!(wide.messages, scene.messages_page());
}
