//! The notices of the system: the one a public demo shows as it starts,
//! that nothing is kept, and the one a tap on an app that cannot be
//! started shows, why it cannot open and what to do. The service draws
//! a notice over everything, the bar and the system UI included, so no
//! app can hide it or draw one like it, and it takes every press until
//! the user taps OK.

use viewwire_sdk::{
    Font, HorizontalAlignment, LayerId, PointerEvent, PointerPhase, Props, Rect, SceneProxy, Text,
    hex, rect, rgba,
};

/// The variable that says the system runs as a public demo, as
/// `start-world.sh --demo` and `install-world.sh --demo` set it.
pub const DEMO_VARIABLE: &str = "WIREOS_DEMO";

/// What the notice says: "Demo version: all app data will be lost once
/// you close the web page.", in lines, since a text layer does not wrap.
pub const DEMO_TITLE: &str = "Demo version";
pub const DEMO_LINES: [&str; 2] = ["All app data will be lost", "once you close the web page."];
/// The height of a line of the notice: about 1.4 times [`FONT_SIZE`].
const LINE_HEIGHT: f32 = 24.0;
/// The width of an average character, as a share of the font size: the
/// estimate ViewWire's labels make (`AVERAGE_ADVANCE` in its
/// `widgets/label.ts`), since only the display can measure text.
const AVERAGE_ADVANCE: f32 = 0.55;

/// An alert of iOS's: white, its label color, and its system blue.
const PANEL_COLOR: u32 = 0xffffff;
const TEXT_COLOR: u32 = 0x1c1c1e;
const BUTTON_COLOR: u32 = 0x007aff;
const BUTTON_TEXT_COLOR: u32 = 0xffffff;
/// The panel's width, in logical pixels: picked to hold the demo's
/// lines with [`MARGIN`] around them. In a viewport too narrow for it
/// and the margins, it is narrower. Its height follows its lines.
const PANEL_WIDTH: f32 = 360.0;
/// The space between the last line and the button: what the demo's
/// panel, picked 168 pixels high for its two lines, left there.
const BUTTON_GAP: f32 = 12.0;
/// The space around the panel's contents, and at least between the panel
/// and the edges of the viewport: picked.
const MARGIN: f32 = 16.0;
/// The OK button: picked.
const BUTTON_WIDTH: f32 = 120.0;
const BUTTON_HEIGHT: f32 = 40.0;
/// The body text of iOS's Human Interface Guidelines.
const FONT_SIZE: f32 = 17.0;
/// The panel's corners, about those of iOS's alert, and the button's:
/// picked.
const PANEL_RADIUS: f32 = 14.0;
const BUTTON_RADIUS: f32 = 8.0;
/// The dimming of everything behind the notice: darker than the system
/// menu's, since nothing behind the notice can be used until it is gone.
/// Picked.
const SCRIM_ALPHA: f32 = 0.55;
/// The space above the title, beyond [`MARGIN`], and between the title
/// and the lines under it: picked.
const TITLE_TOP: f32 = 4.0;
const TITLE_GAP: f32 = 8.0;

/// Whether the environment says the system runs as a public demo.
pub fn demo_from_env() -> bool {
    std::env::var(DEMO_VARIABLE).is_ok_and(|value| value == "1")
}

/// What a notice says under its title.
enum Body {
    /// Lines as they are, as the demo's, written to fit.
    Lines(Vec<String>),
    /// A text wrapped to the panel, as it is wide in the viewport.
    Wrapped(String),
}

impl Body {
    /// The lines of the body in a panel `inner` pixels wide inside.
    fn lines(&self, inner: f32) -> Vec<String> {
        match self {
            Body::Lines(lines) => lines.clone(),
            Body::Wrapped(text) => wrap(text, inner, FONT_SIZE),
        }
    }
}

/// The notice's layers, while it shows.
pub struct Notice {
    scrim: LayerId,
    panel: LayerId,
    title: LayerId,
    body: Body,
    /// Each line of the body, as it was last laid out.
    lines: Vec<LayerId>,
    button: LayerId,
    /// The pointer that went down on OK.
    pressed: Option<u32>,
}

/// The width of the panel in a viewport `width` wide.
fn panel_width(width: f32) -> f32 {
    PANEL_WIDTH.min(width - 2.0 * MARGIN).max(0.0)
}

/// The height of a panel with `lines` lines under its title.
fn panel_height(lines: usize) -> f32 {
    let text = (1 + lines) as f32 * LINE_HEIGHT;
    2.0 * MARGIN + TITLE_TOP + text + TITLE_GAP + BUTTON_GAP + BUTTON_HEIGHT
}

/// The panel's frame in a viewport of `size` with `lines` lines:
/// centered, and no wider than the viewport leaves room for.
fn panel_frame((width, height): (f32, f32), lines: usize) -> Rect {
    let panel_width = panel_width(width);
    let panel_height = panel_height(lines);
    rect(
        (width - panel_width) / 2.0,
        ((height - panel_height) / 2.0).max(0.0),
        panel_width,
        panel_height,
    )
}

/// `text` in lines of at most `width` logical pixels at `font_size`, as
/// far as the estimate of a character's width tells, broken between
/// words; a word longer than a line has a line of its own. A text layer
/// does not wrap, so the lines are made here.
pub fn wrap(text: &str, width: f32, font_size: f32) -> Vec<String> {
    let most = ((width / (AVERAGE_ADVANCE * font_size)).floor() as usize).max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.is_empty() {
            line = word.to_owned();
        } else if line.chars().count() + 1 + word.chars().count() <= most {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// A text layer of the notice.
fn label(ui: &mut SceneProxy, content: &str, font: Font) -> LayerId {
    ui.create_layer(
        Props::new()
            .text(
                Text::new(content)
                    .font(font)
                    .align(HorizontalAlignment::Center),
            )
            .text_color(hex(TEXT_COLOR)),
    )
}

fn body_font() -> Font {
    Font::new("sans-serif", FONT_SIZE)
}

impl Notice {
    /// The demo's notice for a viewport of `size`, with no parent yet.
    pub fn demo(ui: &mut SceneProxy, size: (f32, f32)) -> Notice {
        let lines = DEMO_LINES.map(str::to_owned).to_vec();
        Notice::new(ui, size, DEMO_TITLE, Body::Lines(lines))
    }

    /// The notice that the app `name` cannot open, for `why`, the
    /// sentence of why and what to do, for a viewport of `size`.
    pub fn cannot_open(ui: &mut SceneProxy, size: (f32, f32), name: &str, why: &str) -> Notice {
        let title = format!("{name} cannot open");
        Notice::new(ui, size, &title, Body::Wrapped(why.to_owned()))
    }

    fn new(ui: &mut SceneProxy, size: (f32, f32), title: &str, body: Body) -> Notice {
        let scrim = ui.create_layer(Props::new());
        let panel = ui.create_layer(
            Props::new()
                .background_color(hex(PANEL_COLOR))
                .corner_radius(PANEL_RADIUS),
        );
        let title = label(ui, title, Font::new("sans-serif", FONT_SIZE).weight(600));
        let button = ui.create_layer(
            Props::new()
                .background_color(hex(BUTTON_COLOR))
                .corner_radius(BUTTON_RADIUS)
                .text(
                    Text::new("OK")
                        .font(Font::new("sans-serif", FONT_SIZE).weight(600))
                        .align(HorizontalAlignment::Center),
                )
                .text_color(hex(BUTTON_TEXT_COLOR)),
        );
        ui.set_children(scrim, &[panel]);
        let mut notice = Notice {
            scrim,
            panel,
            title,
            body,
            lines: Vec::new(),
            button,
            pressed: None,
        };
        notice.resize(ui, size);
        notice
    }

    /// The layer to put on the screen, over everything.
    pub fn layer(&self) -> LayerId {
        self.scrim
    }

    /// The OK button's layer.
    #[cfg(test)]
    pub fn button(&self) -> LayerId {
        self.button
    }

    /// Follows a viewport of `size`.
    pub fn resize(&mut self, ui: &mut SceneProxy, (width, height): (f32, f32)) {
        let scrim = rect(0.0, 0.0, width, height);
        ui.set(
            self.scrim,
            Props::new()
                .frame(scrim)
                .background_color(rgba(0.0, 0.0, 0.0, SCRIM_ALPHA)),
        );
        let inner = (panel_width(width) - 2.0 * MARGIN).max(0.0);
        let lines = self.body.lines(inner);
        // The lines are made again, since a narrower panel may break
        // the text in other places.
        for line in self.lines.drain(..) {
            ui.remove(line);
        }
        self.lines = lines
            .iter()
            .map(|line| label(ui, line, body_font()))
            .collect();
        let children: Vec<LayerId> = [self.title]
            .into_iter()
            .chain(self.lines.iter().copied())
            .chain([self.button])
            .collect();
        ui.set_children(self.panel, &children);
        let panel = panel_frame((width, height), self.lines.len());
        ui.set(self.panel, Props::new().frame(panel));
        let text = [self.title].into_iter().chain(self.lines.iter().copied());
        for (index, line) in text.enumerate() {
            let gap = if index == 0 { 0.0 } else { TITLE_GAP };
            let y = MARGIN + TITLE_TOP + index as f32 * LINE_HEIGHT + gap;
            ui.set(
                line,
                Props::new().frame(rect(MARGIN, y, inner, LINE_HEIGHT)),
            );
        }
        ui.set(
            self.button,
            Props::new().frame(rect(
                (panel.width - BUTTON_WIDTH) / 2.0,
                panel.height - MARGIN - BUTTON_HEIGHT,
                BUTTON_WIDTH,
                BUTTON_HEIGHT,
            )),
        );
    }

    /// Takes a pointer event, which is the notice's wherever it is, and
    /// returns whether OK was tapped: pressed and released on it.
    pub fn pointer(&mut self, ui: &SceneProxy, event: &PointerEvent) -> bool {
        let on_button = event
            .layer
            .is_some_and(|layer| ui.is_within(layer, self.button));
        match event.phase {
            PointerPhase::Down if on_button => self.pressed = Some(event.pointer_id),
            PointerPhase::Up | PointerPhase::Cancel => {
                let was = self.pressed.take() == Some(event.pointer_id);
                return was && on_button && event.phase == PointerPhase::Up;
            }
            _ => {}
        }
        false
    }

    /// Removes the notice.
    pub fn remove(self, ui: &mut SceneProxy) {
        ui.remove(self.scrim);
    }
}
