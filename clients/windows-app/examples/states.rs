use airborne_app::{buddy::*, paint::*};
fn main() {
    let f = std::env::args().collect::<Vec<_>>();
    let fonts = Fonts::load(&f[1], &f[2]).unwrap();
    let dark = f.get(4).is_some();
    let p = if dark { DARK } else { LIGHT };
    let names = [
        (State::Idle, ""),
        (State::Listening, "Listening"),
        (State::Thinking, "Thinking"),
        (State::Working, "Working"),
        (State::Paused, "Paused"),
        (State::Error, "Can't find Search"),
        (State::Done, "Done"),
    ];
    let mut px = tiny_skia::Pixmap::new(7 * 300, 440).unwrap();
    px.fill(if dark {
        tiny_skia::Color::from_rgba8(0x15, 0x17, 0x1c, 255)
    } else {
        tiny_skia::Color::from_rgba8(0xf2, 0xf3, 0xf5, 255)
    });
    let mut c = Canvas {
        px,
        origin: (0.0, 0.0),
        scale: 2.0,
        fonts: &fonts,
        p,
    };
    for (i, (s, l)) in names.iter().enumerate() {
        let mut b = Buddy::new((150.0 * i as f64 + 37.0, 7.0), 0.0);
        b.set(*s, l, 5.0);
        b.mic = 0.6;
        if *s == State::Done {
            b.burst = Some(4.9);
        }
        b.pose.shake = 0.0;
        c.buddy(&b, 5.6 - 0.0);
        c.pill(&b, 5.6);
    }
    let mut b = Buddy::new((260.0, 100.0), 0.0);
    b.ask("a", "Press Search", 30.0, 1.0);
    c.buddy(&b, 1.5);
    c.pill(&b, 3.0);
    let mut b = Buddy::new((560.0, 120.0), 0.0);
    b.say("I found one result: Jev Lindqvist. Want me to open it?", false, 0.0);
    c.buddy(&b, 2.0);
    c.bubble(&b, 2.0, false);
    let mut b = Buddy::new((60.0, 170.0), 0.0);
    b.fly((120.0, 110.0), true, 1.0);
    b.advance((0.0, 0.0), 1.3);
    c.buddy(&b, 1.3);
    let mut b = Buddy::new((0.0, 0.0), 0.0);
    b.draw(Shape::Arrow((880.0, 190.0), (960.0, 130.0)), 99.0);
    b.draw(Shape::Circle([940.0, 90.0, 70.0, 40.0]), 99.0);
    b.draw(Shape::Text((980.0, 140.0), "Click here".into()), 99.0);
    c.ink(&b, 1.0);
    c.px.save_png(&f[3]).unwrap();
}
