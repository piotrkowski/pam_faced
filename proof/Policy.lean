inductive State where
  | start | camera | face | matched | accepted | denied
  deriving DecidableEq, Repr

inductive Event where
  | opened | seen | matchOk | eof | error
  deriving DecidableEq, Repr

open State Event

def step : State → Event → State
  | start, opened => camera
  | camera, seen => face
  | face, matchOk => matched
  | matched, eof => accepted
  | _, _ => denied

def trace (events : List Event) := events.foldl step start

theorem fail_closed (s : State) (es : List Event) :
    (error :: es).foldl step s = denied := by
  have sticky : es.foldl step denied = denied := by
    induction es with
    | nil => rfl
    | cons e _ ih => cases e <;> exact ih
  cases s <;> exact sticky

theorem only_complete_scan (es : List Event) :
    trace es = accepted ↔ es = [opened, seen, matchOk, eof] := by
  have sticky (xs : List Event) : xs.foldl step denied = denied := by
    induction xs with
    | nil => rfl
    | cons e _ ih => cases e <;> exact ih
  unfold trace
  cases es with
  | nil => simp
  | cons a xs =>
    cases a <;> simp [step, sticky]
    cases xs with
    | nil => simp
    | cons b ys =>
      cases b <;> simp [step, sticky]
      cases ys with
      | nil => simp
      | cons c zs =>
        cases c <;> simp [step, sticky]
        cases zs with
        | nil => simp
        | cons d ws =>
          cases d <;> simp [step, sticky]
          cases ws with
          | nil => simp
          | cons e _ => cases e <;> simp [step, sticky]

def finish (s : State) (clean timely : Bool) : State :=
  if clean && timely then step s eof else denied

theorem commit_iff (es : List Event) (clean timely : Bool) :
    finish (trace es) clean timely = accepted ↔
      es = [opened, seen, matchOk] ∧ clean = true ∧ timely = true := by
  have h := only_complete_scan (es ++ [eof])
  simp [trace, List.foldl_append] at h
  cases clean <;> cases timely <;> simp [finish, trace, h]
  exact Iff.of_eq (List.append_cancel_right_eq es [eof] [opened, seen, matchOk])

def variant {α : Type} [Repr α] (v : α) : String :=
  ((reprStr v).splitOn ".").getLast!.capitalize

def main : IO Unit := do
  let states := [start, camera, face, matched, accepted, denied]
  let events := [opened, seen, matchOk, error]
  IO.println "#[derive(Clone, Copy, Debug, PartialEq, Eq)]"
  IO.println "pub(crate) enum State {"
  for s in states do IO.println s!"    {variant s},"
  IO.println "}"
  IO.println ""
  IO.println "pub(crate) enum Event {"
  for e in events do IO.println s!"    {variant e},"
  IO.println "}"
  IO.println ""
  IO.println "pub(crate) fn step(state: State, event: Event) -> State {"
  IO.println "    match (state, event) {"
  for s in states do
    for e in events do
      if step s e != denied then
        IO.println s!"        (State::{variant s}, Event::{variant e}) => State::{variant (step s e)},"
  IO.println "        _ => State::Denied,"
  IO.println "    }"
  IO.println "}"

  IO.println ""
  IO.println "pub(crate) fn finish(state: State, clean: bool, timely: bool) -> State {"
  IO.println "    match (state, clean, timely) {"
  for s in states do
    for clean in [true, false] do
      for timely in [true, false] do
        let result := finish s clean timely
        if result != denied then
          IO.println s!"        (State::{variant s}, {clean}, {timely}) => State::{variant result},"
  IO.println "        _ => State::Denied,"
  IO.println "    }"
  IO.println "}"
