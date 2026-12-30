//! Pages for a moment: their button closes them too.

use super::*;
use crate::view::Body;

fn page(b: &Bench) -> &'static str {
    match b.view.as_ref().unwrap().body {
        Body::Mix(_) => "mix",
        Body::Device(_) => "device",
        Body::Choices(_) => "choices",
        Body::Setup(_) => "setup",
        _ => "another",
    }
}

#[test]
fn the_second_press_goes_back_to_the_page_before() {
    let mut b = Bench::ready();
    for (home, name) in [(Button::Mix, "mix"), (Button::Device, "device")] {
        for aside in [Button::Scale, Button::Setup, Button::Convert] {
            b.press(home);
            b.press(aside);
            assert_ne!(page(&b), name, "{aside:?}");
            b.press(aside);
            assert_eq!(page(&b), name, "{aside:?}");
        }
        // over another one: still the page before all of them
        b.press(Button::Scale);
        b.press(Button::Setup);
        b.press(Button::Setup);
        assert_eq!(page(&b), name);
    }
    // the others stay: their second press does something else
    b.press(Button::Mix);
    b.press(Button::Mix);
    assert_eq!(page(&b), "mix");
}
