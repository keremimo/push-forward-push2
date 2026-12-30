//! Pages and buttons of different parts, one after the other.

use super::shelf::Shelf;
use super::*;

fn page(b: &Bench) -> &'static str {
    b.ui.pages[b.ui.page].name()
}

fn hold(b: &mut Bench, button: Button) {
    b.press(button);
    b.wait(600);
    b.release(button);
}

fn alone(b: &Bench) -> bool {
    matches!(&b.view.as_ref().unwrap().body, Body::Mix(m) if m.alone.is_some())
}

#[test]
fn pages_open_from_the_browser_and_it_goes_back_to_them() {
    for button in [Button::Clip, Button::Convert, Button::Quantize] {
        let mut b = Bench::clip();
        let open = |b: &mut Bench| if button == Button::Quantize { hold(b, button) } else { drop(b.press(button)) };
        b.press(Button::Browse);
        open(&mut b);
        let name = page(&b);
        assert_eq!(name, format!("{button:?}").to_lowercase());
        assert_eq!(b.saved.last().unwrap()["page"], name);
        // the browser was closed: its button opens it, and does not close it
        for close in [Button::Browse, Button::Lower(3)] {
            b.press(Button::Browse);
            assert_eq!(page(&b), "browse");
            b.press(close);
            assert_eq!(page(&b), name);
        }
        b.press(Button::Mix);
        assert!(page(&b) == "mix" && !alone(&b));
    }
}

#[test]
fn mix_shows_one_track_only_when_its_button_is_pressed_on_it() {
    let mut b = Bench::clip();
    hold(&mut b, Button::Quantize);
    hold(&mut b, Button::Quantize); // it is open
    assert_eq!(page(&b), "quantize");
    b.press(Button::Mix);
    assert!(!alone(&b));
    b.press(Button::Browse);
    b.press(Button::Browse);
    assert!(page(&b) == "mix" && !alone(&b));
    b.press(Button::Mix);
    assert!(alone(&b));
    hold(&mut b, Button::Quantize);
    b.press(Button::Mix);
    assert!(alone(&b)); // as it was
}

#[test]
fn a_preview_ends_when_quantize_is_held() {
    let mut s = Shelf::new();
    s.walk(&["Samples", "s0.wav"]);
    s.press(Button::Lower(0));
    s.run(25);
    s.log.clear();
    s.press(Button::Quantize);
    s.run(600);
    s.press(Input::Release(Button::Quantize));
    assert_eq!(page(&s.b), "quantize");
    assert_eq!(s.log, [json!({"ns": "browser", "cmd": "preview_stop"})]); // and nothing is quantized for it
}

#[test]
fn fixed_length_takes_the_lower_buttons_of_each_page() {
    for button in [Button::Browse, Button::AddTrack, Button::Setup, Button::Convert, Button::Mix, Button::Device, Button::Clip] {
        let mut b = Bench::clip();
        b.press(button);
        b.wait(300);
        let before = b.view.clone().unwrap().body;
        let settings = b.saved.last().cloned().unwrap_or_default();
        b.press(Button::FixedLength);
        b.wait(300);
        assert!(matches!(b.view.as_ref().unwrap().body, Body::Row(_)), "{button:?}");
        for n in 0..8 {
            assert_eq!(b.press(Button::Lower(n)), [] as [Value; 0], "{button:?}");
            let on = |n: u8| b.button(Button::Lower(n).cc());
            let other = on((n + 1) % 8);
            assert!(other > 0 && (0..8).all(|m| (on(m) == other) == (m != n)), "{button:?} {n}");
        }
        b.press(Button::Lower(4));
        b.release(Button::FixedLength);
        assert!(b.view.as_ref().unwrap().body == before, "{button:?}");
        let mut now = b.saved.last().cloned().unwrap();
        assert_eq!((now["fixed"].take(), now["fixed_length"].take()), (json!(1), json!(5)));
        now.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        if settings != Value::Null {
            assert_eq!(now, settings, "{button:?}");
        }
    }
}
