//! What the screen says of power and lights.

use super::*;

#[test]
fn on_usb_power_the_buttons_only_glow_and_the_screen_says_why() {
    let mut b = Bench::ready();
    let (metronome, tap) = (9, 3);
    b.on(Msg::Power(Power::Own));
    assert_eq!((b.button(metronome), b.button(tap)), (127, 14));
    assert_eq!(b.view.as_ref().unwrap().note, None);
    b.on(Msg::Power(Power::Usb));
    assert_eq!((b.button(metronome), b.button(tap)), (40, 6));
    assert_eq!(b.view.as_ref().unwrap().note, Some("DIM: USB POWER ONLY"));
    b.wait(4000);
    b.on(Msg::Power(Power::Usb)); // asked again and again
    b.wait(999);
    assert!(b.view.as_ref().unwrap().note.is_some());
    b.wait(1);
    assert_eq!(b.view.as_ref().unwrap().note, None);
    // after a new plug it is said again
    b.on(Msg::Unplugged);
    b.on(Msg::Plugged);
    b.on(Msg::Power(Power::Usb));
    assert!(b.view.as_ref().unwrap().note.is_some());
}

#[test]
fn until_we_know_it_is_usb_power() {
    let b = Bench::ready();
    assert_eq!(b.button(3), 6);
    assert_eq!(b.view.as_ref().unwrap().note, None);
}

#[test]
fn the_screen_says_why_the_lights_are_off() {
    let mut b = Bench::ready();
    b.on(Msg::Dark(true));
    b.on(Msg::Power(Power::Usb));
    assert_eq!(b.view.as_ref().unwrap().note, Some("LIGHTS OFF: PLUG IN ITS POWER SUPPLY"));
    b.wait(20_000);
    assert!(b.view.as_ref().unwrap().note.is_some());
    b.on(Msg::Dark(false));
    assert_eq!(b.view.as_ref().unwrap().note, None);
}
