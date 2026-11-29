//! A run of one sender's lines (the user's rule, 29 Nov 2026): its first line has their
//! picture, name and time; each one after it only its time, in the gutter, "until someone else
//! speaks, day changes, or more than 7 messages". No gap in time ends it.

use super::*;

/// Whether each line said in #api carries on a run, in order.
fn continues(scene: &Scene) -> Vec<bool> {
    let offset = chrono::FixedOffset::east_opt(0).unwrap();
    let lines = scene.lines("#api", offset, false);
    let said = lines.iter().filter(|line| line.speaker.is_some());
    said.map(|line| line.continues).collect()
}

/// What `nick` says in #api at `time` on 30 Oct 2026.
fn says(nick: &str, time: &str) -> String {
    format!("@time=2026-10-30T{time}.000Z :{nick}!u@h PRIVMSG #api :at {time}")
}

#[test]
fn a_run_goes_on_however_long_after_its_sender_last_spoke() {
    let mut scene = Scene::in_api();
    scene.hears(&[&says("bob", "04:31:00"), &says("bob", "08:23:00")]);
    assert_eq!(continues(&scene), [false, true]);
}

#[test]
fn someone_else_speaking_ends_a_run() {
    let mut scene = Scene::in_api();
    let lines = [
        says("bob", "08:23:00"),
        says("bob", "08:23:30"),
        says("eve", "08:24:00"),
        says("bob", "08:24:10"),
    ];
    scene.hears(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(continues(&scene), [false, true, false, false]);
}

#[test]
fn a_new_day_ends_a_run() {
    let mut scene = Scene::in_api();
    scene.hears(&[
        "@time=2026-10-29T23:59:00.000Z :bob!u@h PRIVMSG #api :good night",
        "@time=2026-10-30T00:01:00.000Z :bob!u@h PRIVMSG #api :still here",
    ]);
    assert_eq!(continues(&scene), [false, false]);
}

#[test]
fn a_run_is_seven_lines_at_most_then_headed_again() {
    let mut scene = Scene::in_api();
    let lines: Vec<String> = (10..19)
        .map(|s| says("bob", &format!("08:23:{s}")))
        .collect();
    scene.hears(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(
        continues(&scene),
        [false, true, true, true, true, true, true, false, true]
    );
}
