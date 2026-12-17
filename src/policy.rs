#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Start,
    Camera,
    Face,
    Matched,
    Accepted,
    Denied,
}

pub(crate) enum Event {
    Opened,
    Seen,
    MatchOk,
    Error,
}

pub(crate) fn step(state: State, event: Event) -> State {
    match (state, event) {
        (State::Start, Event::Opened) => State::Camera,
        (State::Camera, Event::Seen) => State::Face,
        (State::Face, Event::MatchOk) => State::Matched,
        _ => State::Denied,
    }
}

pub(crate) fn finish(state: State, clean: bool, timely: bool) -> State {
    match (state, clean, timely) {
        (State::Matched, true, true) => State::Accepted,
        _ => State::Denied,
    }
}
