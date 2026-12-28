use serde_json::{Value, json};
use viewwire_sdk::{GesturePhase, PointerEvent, PointerPhase, SceneGraphApp, SceneProxy};

use super::testing::{Channel, Display, StandIn, StandIns, close_to};
use super::*;
use crate::registry::{LAUNCHER_APP, registered};

/// Where the launcher app says the icon of the app it asks for is.
pub(super) const ICON: Rect = Rect {
    x: 61.6,
    y: 61.6,
    width: 88.0,
    height: 88.0,
};

/// The color of the stand-in for `entry`'s app.
pub(super) fn shown(entry: &RegisteredApp) -> u32 {
    !entry.color & 0xff_ffff
}

/// A service on a display, with stand-ins for the launcher app and the
/// apps, and the launcher app's end of its system channel.
pub(super) struct Harness {
    pub(super) service: Service,
    pub(super) ui: SceneProxy,
    pub(super) display: Display,
    pub(super) start: StandIns,
    pub(super) channel: Channel,
}

impl Harness {
    pub(super) fn new() -> Harness {
        Harness::with(StandIns::default(), &LAUNCHER_APP)
    }

    pub(super) fn with(start: StandIns, launcher_app: &'static RegisteredApp) -> Harness {
        Harness::of(start, APPS, launcher_app)
    }

    /// A harness for the apps of `registry`.
    pub(super) fn of(
        start: StandIns,
        registry: &'static [RegisteredApp],
        launcher_app: &'static RegisteredApp,
    ) -> Harness {
        let mut service = Service::of(start.clone(), registry, launcher_app);
        let mut ui = SceneProxy::new();
        service.start(&mut ui);
        let mut display = Display::new();
        display.apply(&mut ui);
        let channel = start.channel();
        Harness {
            service,
            ui,
            display,
            start,
            channel,
        }
    }

    /// Lets the service see what arrived, and shows what it changed.
    pub(super) fn tick(&mut self) {
        self.service.tick(&mut self.ui);
        self.display.apply(&mut self.ui);
    }

    /// Asks for `method` as the launcher app would, and returns the
    /// response and the events the service sent.
    pub(super) fn ask(&mut self, method: &str, params: Value) -> Vec<Value> {
        self.channel.ask(method, params);
        self.tick();
        self.channel.received()
    }

    /// Asks for app `id` to be opened out of [`ICON`], and lets its
    /// animations finish.
    pub(super) fn open(&mut self, id: &str) -> Vec<Value> {
        let received = self.ask("apps.open", json!({"id": id, "icon": icon(ICON)}));
        self.display.now += 1000.0;
        received
    }

    /// The stand-in for the app `program` that was started last.
    pub(super) fn app(&self, program: &str) -> StandIn {
        self.start.of(program).pop().expect("started")
    }

    /// The events the service sent since they were last asked for, as
    /// their methods and the apps they are about.
    pub(super) fn events(&mut self) -> Vec<(String, String)> {
        events(&self.channel.received())
    }

    /// Reports `phase` of pointer `pointer_id` at `at`, over the layer
    /// the display finds there.
    fn pointer(&mut self, phase: PointerPhase, pointer_id: u32, (x, y): (f32, f32)) {
        let layer = self.display.hit(x, y);
        let event = PointerEvent::new(phase, pointer_id, x, y, layer);
        self.service.pointer(&mut self.ui, &event);
        self.display.apply(&mut self.ui);
    }

    /// Presses and releases at `at`.
    pub(super) fn tap(&mut self, at: (f32, f32)) {
        self.pointer(PointerPhase::Down, 1, at);
        self.pointer(PointerPhase::Up, 1, at);
    }

    /// Lets the service see that a closing app's animation is over.
    pub(super) fn end_closing(&mut self) {
        self.service.finish_closing();
        self.tick();
    }
}

pub(super) fn icon(at: Rect) -> Value {
    json!({"x": at.x, "y": at.y, "width": at.width, "height": at.height})
}

/// The events among `messages`.
pub(super) fn events(messages: &[Value]) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let events = messages
        .iter()
        .filter(|message| message.get("id").is_none());
    events
        .map(|event| (text(&event["method"]), text(&event["params"]["id"])))
        .collect()
}

pub(super) fn one(method: &str, id: &str) -> Vec<(String, String)> {
    vec![(method.to_owned(), id.to_owned())]
}

#[test]
fn the_launcher_app_fills_the_screen_and_is_told_the_apps() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    assert_eq!(home.log(), ["viewport 800 600"]);
    let whole = rect(0.0, 0.0, 800.0, 600.0);
    assert!(close_to(
        harness.display.fills(shown(&LAUNCHER_APP))[0],
        whole
    ));
    // The bar is hidden.
    assert!(harness.display.find_text("‹ Home").is_empty());
    let listed = harness.ask("apps.list", json!({}));
    assert_eq!(listed[0]["result"]["apps"][0]["id"], APPS[0].program);
    assert_eq!(
        listed[0]["result"]["apps"].as_array().unwrap().len(),
        APPS.len()
    );
}

#[test]
fn the_app_grows_out_of_its_icon() {
    let mut harness = Harness::new();
    let slot = slot_frame(harness.ui.viewport());
    let received = harness.ask("apps.open", json!({"id": "calculator", "icon": icon(ICON)}));
    assert_eq!(received[0]["result"], json!({}));
    assert_eq!(events(&received), one("apps.opened", "calculator"));
    // A copy of the icon is where the icon is, and the app is not
    // visible yet.
    let display = &mut harness.display;
    let fills = display.fills(registered("calculator").color);
    assert!(fills.len() == 1 && close_to(fills[0], ICON), "{fills:?}");
    assert!(display.fills(shown(registered("calculator"))).is_empty());

    // Halfway, the copy is between the icon and the slot.
    display.now += f64::from(OPEN_MS) / 2.0;
    let growing = display.fills(registered("calculator").color)[0];
    assert!(growing[2] > ICON.width && growing[2] < slot.width);

    // At the end, it is gone and the app fills the slot, below the bar
    // with its name.
    display.now += f64::from(OPEN_MS);
    assert!(display.fills(registered("calculator").color).is_empty());
    assert!(close_to(
        display.fills(shown(registered("calculator")))[0],
        slot
    ));
    assert_eq!(display.find_text("Calculator").len(), 1);
    assert_eq!(harness.app("calculator").log(), ["viewport 800 552"]);
}

#[test]
fn an_app_that_ends_by_itself_shrinks_into_its_icon_before_it_is_removed() {
    let mut harness = Harness::new();
    let home_layers = harness.ui.layer_count();
    harness.open("calculator");
    harness.tick();
    assert!(harness.events().is_empty());

    harness.app("calculator").end();
    harness.tick();
    assert_eq!(harness.events(), one("apps.closing", "calculator"));
    // The app stays while it shrinks, and the copy is a tile again at
    // the end.
    assert!(harness.ui.layer_count() > home_layers);
    assert!(harness.service.tick_interval().is_some());
    harness.display.now += f64::from(CLOSE_MS);
    let fills = harness.display.fills(registered("calculator").color);
    assert!(fills.len() == 1 && close_to(fills[0], ICON), "{fills:?}");
    harness.tick();
    assert!(harness.events().is_empty(), "not gone before its time");

    harness.end_closing();
    assert_eq!(harness.events(), one("apps.closed", "calculator"));
    assert_eq!(harness.ui.layer_count(), home_layers);
    assert_eq!(harness.display.scene.layer_count(), home_layers);
    assert!(
        harness
            .display
            .fills(registered("calculator").color)
            .is_empty()
    );
    assert!(
        harness
            .display
            .fills(shown(registered("calculator")))
            .is_empty()
    );
    // It can be opened again.
    let received = harness.open("calculator");
    assert_eq!(events(&received), one("apps.opened", "calculator"));
}

#[test]
fn opening_an_app_removes_one_still_closing() {
    let mut harness = Harness::new();
    let home_layers = harness.ui.layer_count();
    harness.open("controls");
    // An app that is open is in the way.
    let refused = harness.open("cards");
    assert_eq!(refused[0]["error"]["code"], -32000);
    assert!(harness.start.of("cards").is_empty());

    harness.app("controls").end();
    harness.tick();
    harness.events();
    let received = harness.open("cards");
    let both = [one("apps.closed", "controls"), one("apps.opened", "cards")];
    assert_eq!(events(&received), both.concat());
    // Only the cards remain, as if they had been opened first.
    let mut fresh = Harness::new();
    fresh.open("cards");
    assert_eq!(harness.ui.layer_count(), fresh.ui.layer_count());
    assert_eq!(harness.display.scene.layer_count(), fresh.ui.layer_count());
    assert!(
        harness
            .display
            .fills(shown(registered("controls")))
            .is_empty()
    );
    assert_eq!(harness.display.find_text("Cards").len(), 1);
    // The first closing's time passing does not remove them.
    harness.end_closing();
    assert_eq!(harness.display.fills(shown(registered("cards"))).len(), 1);

    harness.app("cards").end();
    harness.tick();
    harness.end_closing();
    assert_eq!(harness.display.scene.layer_count(), home_layers);
}

#[test]
fn a_running_app_follows_the_viewport_without_moving_the_copy_again() {
    let mut harness = Harness::new();
    harness.open("calculator");
    harness.ui.set_viewport(1000.0, 700.0);
    harness.service.viewport_changed(&mut harness.ui);
    harness.display.apply(&mut harness.ui);
    // The copy of the icon stays hidden, rather than growing again.
    assert!(
        harness
            .display
            .fills(registered("calculator").color)
            .is_empty()
    );
    // Both slots have their new sizes at once.
    assert_eq!(harness.app("launcher").log()[1], "viewport 1000 700");
    assert_eq!(harness.app("calculator").log()[1], "viewport 1000 652");
    let slot = rect(0.0, BAR_HEIGHT, 1000.0, 652.0);
    assert!(close_to(
        harness.display.fills(shown(registered("calculator")))[0],
        slot
    ));
    assert_eq!(harness.display.find_text("Calculator"), [(500.0, 24.0)]);
}

#[test]
fn a_closing_app_shrinks_to_where_its_icon_is_moved() {
    let mut harness = Harness::new();
    harness.open("list");
    let moved = rect(300.0, 200.0, 88.0, 88.0);
    // The icon of an app that is open is noted, and nothing moves.
    let set = harness.ask("apps.setIcon", json!({"id": "list", "icon": icon(ICON)}));
    assert_eq!(set[0]["result"], json!({}));
    assert!(harness.display.fills(registered("list").color).is_empty());

    harness.app("list").end();
    harness.tick();
    harness.ask("apps.setIcon", json!({"id": "list", "icon": icon(moved)}));
    harness.display.now += f64::from(CLOSE_MS);
    let fills = harness.display.fills(registered("list").color);
    assert!(fills.len() == 1 && close_to(fills[0], moved), "{fills:?}");
    // The app's slot shrank onto it too: there the copy is hit, not
    // what is below.
    let hit = harness.display.hit(moved.x + 44.0, moved.y + 44.0);
    assert_eq!(hit, Some(harness.service.screen().copy.layer()));
}

#[test]
fn an_app_that_cannot_be_started_shows_nothing_and_closes_with_home() {
    let mut harness = Harness::new();
    harness
        .start
        .failing
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let received = harness.open("calculator");
    assert_eq!(events(&received), one("apps.opened", "calculator"));
    assert_eq!(harness.display.find_text("Calculator").len(), 1);
    assert!(harness.start.of("calculator").is_empty());
    harness.end_closing();
    assert!(harness.events().is_empty(), "it stays until it is closed");
}

/// On the Home button, and in the middle of [`ICON`].
const HOME_BUTTON: (f32, f32) = (40.0, 20.0);
const ON_ICON: (f32, f32) = (105.6, 105.6);

#[test]
fn home_closes_the_app_and_only_a_bar_that_shows_takes_presses() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    // The bar is hidden, and a hidden layer is not hit.
    harness.tap(HOME_BUTTON);
    assert_eq!(
        home.log()[1..],
        ["Down 40 20 on itself", "Up 40 20 on itself"]
    );

    harness.open("calculator");
    harness.pointer(PointerPhase::Down, 1, HOME_BUTTON);
    assert!(harness.events().is_empty(), "not before it is released");
    harness.pointer(PointerPhase::Up, 1, HOME_BUTTON);
    assert_eq!(harness.events(), one("apps.closing", "calculator"));
    // The press was the service's: neither app heard of it.
    assert_eq!(home.log().len(), 3);
    assert_eq!(harness.app("calculator").log().len(), 1);
    harness.display.now += 1000.0;
    harness.end_closing();
    assert_eq!(harness.events(), one("apps.closed", "calculator"));
    harness.tap(HOME_BUTTON);
    assert_eq!(home.log().len(), 5);
    assert!(harness.events().is_empty());
}

#[test]
fn an_icon_still_covered_by_its_closing_app_opens_it_again() {
    let mut harness = Harness::new();
    harness.open("calculator");
    harness.tap(HOME_BUTTON);
    harness.display.now += 1000.0;
    harness.events();
    // The animations are over, but the service has not removed the app
    // yet: the copy of the icon still lies over the icon.
    let copy = harness.service.screen().copy.layer();
    assert_eq!(harness.display.hit(ON_ICON.0, ON_ICON.1), Some(copy));
    harness.tap(ON_ICON);
    assert_eq!(harness.events(), one("apps.opened", "calculator"));
    // It is started anew, and grows out of the icon again.
    assert_eq!(harness.start.of("calculator").len(), 2);
    let fills = harness.display.fills(registered("calculator").color);
    assert!(fills.len() == 1 && close_to(fills[0], ICON), "{fills:?}");
    assert_eq!(
        harness.app("launcher").log().len(),
        1,
        "not the icon's press"
    );
    // The time of the first closing passes, and the app stays.
    harness.display.now += 1000.0;
    harness.end_closing();
    assert!(harness.events().is_empty());
    assert_eq!(
        harness.display.fills(shown(registered("calculator"))).len(),
        1
    );
    // A tap on the copy of an app that is not closing opens nothing.
    harness.service.reopen(&mut harness.ui);
    assert_eq!(harness.start.of("calculator").len(), 2);
}

/// The launcher app's icon and the service's copy of it are both
/// pressed while the app closes: the service opens the app again and
/// says so, and then the launcher app's request arrives.
#[test]
fn a_request_for_the_app_the_user_just_opened_again_is_answered_as_done() {
    let mut harness = Harness::new();
    harness.open("calculator");
    harness.tap(HOME_BUTTON);
    harness.display.now += 1000.0;
    harness.tap(ON_ICON);
    assert_eq!(
        harness.events(),
        [
            one("apps.closing", "calculator"),
            one("apps.opened", "calculator")
        ]
        .concat()
    );
    let moved = rect(300.0, 200.0, 88.0, 88.0);
    let received = harness.ask(
        "apps.open",
        json!({"id": "calculator", "icon": icon(moved)}),
    );
    // Not refused, which the launcher app would take for no app open,
    // and nothing more is said or started.
    assert_eq!(received, [json!({"jsonrpc": "2.0", "id": 2, "result": {}})]);
    assert_eq!(harness.start.of("calculator").len(), 2);
    harness.display.now += 1000.0;
    let slot = slot_frame(harness.ui.viewport());
    assert!(close_to(
        harness.display.fills(shown(registered("calculator")))[0],
        slot
    ));
    // The icon is where the request said: the app shrinks onto it.
    harness.tap(HOME_BUTTON);
    harness.display.now += f64::from(CLOSE_MS);
    let fills = harness.display.fills(registered("calculator").color);
    assert!(fills.len() == 1 && close_to(fills[0], moved), "{fills:?}");
}

#[test]
fn presses_in_the_slot_go_to_the_app_and_the_launcher_app_is_covered() {
    let mut harness = Harness::new();
    let home = harness.app("launcher");
    harness.tap((100.0, 100.0));
    assert_eq!(home.log().len(), 3);
    harness.open("cards");
    let cards = harness.app("cards");
    harness.tap((100.0, 100.0));
    // In the slot's coordinates, which begin below the bar.
    assert_eq!(
        cards.log()[1..],
        ["Down 100 52 on itself", "Up 100 52 on itself"]
    );
    assert_eq!(home.log().len(), 3);
    // A gesture goes to the app whose layer its handle is.
    let mut gesture = GestureEvent {
        phase: GesturePhase::Changed,
        layer: harness.display.hit(100.0, 100.0).unwrap(),
        value: 0.5,
        span: 100.0,
    };
    harness.service.gesture(&mut harness.ui, &gesture);
    assert_eq!(cards.log()[3], "gesture 0.5");
    harness.tap(HOME_BUTTON);
    harness.end_closing();
    gesture.layer = harness.display.hit(100.0, 100.0).unwrap();
    harness.service.gesture(&mut harness.ui, &gesture);
    assert_eq!(home.log()[3], "gesture 0.5");
}

#[test]
fn a_pointer_keeps_the_app_it_went_down_on_and_leaves_the_one_it_moves_off() {
    use PointerPhase::{Down, Leave, Move, Up};
    let mut harness = Harness::new();
    harness.open("list");
    let list = harness.app("list");
    harness.pointer(Move, 1, (100.0, 100.0));
    harness.pointer(Move, 1, HOME_BUTTON);
    assert_eq!(
        list.log()[1..],
        ["Move 100 52 on itself", "Leave 40 -28 on nothing"]
    );
    // Pressed in the app and released on the Home button: the app's. A
    // stand-in sees the service's layer there; an app in a process of
    // its own is told of none.
    harness.pointer(Down, 2, (100.0, 100.0));
    harness.pointer(Move, 2, HOME_BUTTON);
    harness.pointer(Up, 2, HOME_BUTTON);
    assert_eq!(
        list.log()[4..],
        ["Move 40 -28 on another", "Up 40 -28 on another"]
    );
    assert!(harness.events().is_empty(), "Home was not tapped");

    // The pointer can move over a closing app, and leave the screen.
    harness.tap(HOME_BUTTON);
    harness.pointer(Move, 1, ON_ICON);
    harness.pointer(Leave, 1, ON_ICON);
    harness.end_closing();
    let closed = [one("apps.closing", "list"), one("apps.closed", "list")];
    assert_eq!(harness.events(), closed.concat());
    // A press that began on an app does not end on the next.
    harness.open("list");
    harness.pointer(Down, 1, (100.0, 100.0));
    harness.app("list").end();
    harness.tick();
    harness.open("cards");
    harness.pointer(Up, 1, (100.0, 100.0));
    assert_eq!(harness.app("cards").log().len(), 1);
}
