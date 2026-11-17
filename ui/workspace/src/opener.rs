use crate::file_identity::BatchId;
use crate::opening::{Failure, Opening, Unopened};
use crate::{Identified, Workspace};
use bviz_input::Named;
use bviz_sniff::Kind;
use gpui::{App, AsyncApp, Global, Task, WeakEntity, Window};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How an app opens the files its user names to a window while it runs, by
/// the window's Open files action or by dropping them on the window. Without
/// one, a window offers neither.
#[derive(Clone)]
pub struct PathOpener(Rc<Open>);

type Open = dyn Fn(Vec<Handed>, PendingOpen, &mut Window, &mut App);

/// A file handed to the app to open, with the kind to read it as where one is
/// named for it; its head tells what it holds where none is.
pub type Handed = (Identified<Named>, Option<Kind>);

impl Global for PathOpener {}

impl PathOpener {
    /// An opener calling `open` with the files named, at least one, and the
    /// opening of them the window shows, which `open` settles through
    /// [`PendingOpen::settle`] once their views stand, holding the work it
    /// starts on [`PendingOpen::work`] so that cancelling the opening stops
    /// it. Each file's identity goes on the [`Member`](crate::Member) reading
    /// it, through [`Member::read_from`](crate::Member::read_from). `open`
    /// runs inside an update of that workspace, so it reaches the workspace
    /// only from work it defers, such as a task it spawns on `window`.
    pub fn new(open: impl Fn(Vec<Handed>, PendingOpen, &mut Window, &mut App) + 'static) -> Self {
        Self(Rc::new(open))
    }

    pub(crate) fn open(
        &self,
        files: Vec<Handed>,
        pending: PendingOpen,
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.0)(files, pending, window, cx);
    }
}

/// Files a window shows as being opened until this is settled. Dropped
/// unsettled, as where the work opening them is lost, it settles every file
/// still on its way as not opened.
#[must_use = "a window shows the files as being opened until this is settled"]
pub struct PendingOpen {
    workspace: WeakEntity<Workspace>,
    /// The note the window shows the opening as.
    pub(crate) note: u64,
    /// The files being opened, as the window holds them.
    pub(crate) batch: BatchId,
    work: OpenWork,
    /// Reaches the workspace from wherever this is settled or dropped, until
    /// it is settled.
    app: Option<AsyncApp>,
}

impl PendingOpen {
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        note: u64,
        batch: BatchId,
        work: OpenWork,
        cx: &App,
    ) -> Self {
        Self {
            workspace,
            note,
            batch,
            work,
            app: Some(cx.to_async()),
        }
    }

    /// What stops the work opening the files, where the user cancels the
    /// opening from its note.
    pub fn work(&self) -> &OpenWork {
        &self.work
    }

    /// The workspace of the window the files were named to.
    pub fn workspace(&self) -> &WeakEntity<Workspace> {
        &self.workspace
    }

    /// Settles the opening, its files' views standing in the window but for
    /// `failures`, which the window goes on showing until the user dismisses
    /// them.
    pub fn settle(mut self, failures: Vec<Failure>) {
        self.close(move |opening| opening.settle(failures));
    }

    /// Replaces the window's note of the opening with what `settle` leaves of
    /// it, from a task of its own, as this may be settled or dropped inside
    /// an update of the workspace.
    fn close(&mut self, settle: impl FnOnce(Opening) -> Option<Unopened> + 'static) {
        let Some(app) = self.app.take() else {
            return;
        };
        let (workspace, note, batch) = (self.workspace.clone(), self.note, self.batch);
        app.spawn(async move |cx| {
            (workspace.update(cx, |workspace, cx| {
                workspace.settle_opening(note, batch, settle, cx)
            }))
            .ok();
        })
        .detach();
    }
}

impl Drop for PendingOpen {
    fn drop(&mut self) {
        self.close(Opening::lose);
    }
}

/// The work under way to open the files of a [`PendingOpen`], stopped as its
/// user cancels the opening. A clone stops the same work.
#[derive(Clone, Default)]
pub struct OpenWork(Rc<Stops>);

#[derive(Default)]
struct Stops {
    cancelled: Cell<bool>,
    stops: RefCell<Vec<Box<dyn FnOnce()>>>,
}

impl OpenWork {
    /// Runs `stop` as the opening is cancelled, or at once where it has been.
    pub fn on_cancel(&self, stop: impl FnOnce() + 'static) {
        if self.0.cancelled.get() {
            stop();
        } else {
            self.0.stops.borrow_mut().push(Box::new(stop));
        }
    }

    /// Holds `task` until it ends, dropping it, which ends it, as the opening
    /// is cancelled.
    pub fn hold(&self, task: Task<()>) {
        self.on_cancel(move || drop(task));
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.get()
    }

    pub(crate) fn cancel(&self) {
        self.0.cancelled.set(true);
        // Taken out before any runs, so that a stop may register another.
        let stops = self.0.stops.take();
        for stop in stops {
            stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting(stopped: &Rc<Cell<u32>>) -> impl FnOnce() + 'static {
        let stopped = Rc::clone(stopped);
        move || stopped.set(stopped.get() + 1)
    }

    #[test]
    fn cancelling_runs_each_stop_once() {
        let work = OpenWork::default();
        let stopped = Rc::new(Cell::new(0));
        work.on_cancel(counting(&stopped));
        work.clone().on_cancel(counting(&stopped));
        assert_eq!(stopped.get(), 0);
        assert!(!work.is_cancelled());
        work.cancel();
        assert_eq!(stopped.get(), 2);
        work.cancel();
        assert_eq!(stopped.get(), 2);
        assert!(work.is_cancelled());
    }

    #[test]
    fn a_stop_added_after_the_cancel_runs_at_once() {
        let work = OpenWork::default();
        work.cancel();
        let stopped = Rc::new(Cell::new(0));
        work.on_cancel(counting(&stopped));
        assert_eq!(stopped.get(), 1);
    }

    #[test]
    fn a_stop_may_add_another() {
        let work = OpenWork::default();
        let stopped = Rc::new(Cell::new(0));
        let again = work.clone();
        let inner = counting(&stopped);
        work.on_cancel(move || again.on_cancel(inner));
        work.cancel();
        assert_eq!(stopped.get(), 1);
    }
}
