//! Files named to a window together, as the window shows them from when they
//! are named until their views stand.

use crate::named_label;
use bviz_input::Named;
use bviz_links::Fetchable;
use gpui::SharedString;
use std::fmt::Display;

/// A file of an [`Opening`].
pub(crate) struct OpeningFile {
    pub(crate) label: SharedString,
    pub(crate) state: FileState,
    /// The URL a document fetched by URL is asked for at; `None` for a file.
    pub(crate) fetched_from: Option<Fetchable>,
    /// Taken out of what the opening shows and leaves unopened, as a document
    /// a note of its own tells of, or one the user chose not to open again.
    pub(crate) withdrawn: bool,
}

impl OpeningFile {
    /// A file of `label` in `state`.
    pub(crate) fn file(label: SharedString, state: FileState) -> Self {
        Self {
            label,
            state,
            fetched_from: None,
            withdrawn: false,
        }
    }
}

pub(crate) enum FileState {
    /// Being read into memory, as a browser hands a file over: `read` of its
    /// `total` bytes so far.
    #[cfg(any(test, all(target_family = "wasm", not(target_feature = "atomics"))))]
    Reading { read: u64, total: u64 },
    /// Being fetched by URL: `read` bytes of it so far, of the `total` its
    /// response declares where it declares one.
    #[cfg(any(test, target_family = "wasm"))]
    Fetching { read: u64, total: Option<u64> },
    /// Handed to the app, which is telling what it holds and opening its views.
    Opening,
    /// Why it does not open.
    Failed(SharedString),
}

/// A file handed to the app that did not open, and why.
pub struct Failure {
    at: usize,
    reason: SharedString,
}

impl Failure {
    /// The file at `at` among those handed to the app did not open, for
    /// `reason`.
    pub fn new(at: usize, reason: impl Display) -> Self {
        Self {
            at,
            reason: reason.to_string().into(),
        }
    }
}

/// A file of a settled [`Opening`] that did not open, and why.
struct Unopenable {
    label: SharedString,
    reason: SharedString,
    fetched_from: Option<Fetchable>,
}

/// Files named to a window together, some still on their way to their views.
pub(crate) struct Opening(Vec<OpeningFile>);

/// The files of an [`Opening`] that did not open once it settled, at least
/// one.
pub(crate) struct Unopened(Vec<Unopenable>);

/// How a line shows its file's state.
pub(crate) enum Shown<'a> {
    #[cfg(any(test, target_family = "wasm"))]
    Plain(SharedString),
    /// Work under way with no end to measure its progress against, which the
    /// line marks as busy so it does not read as stalled.
    Busy(SharedString),
    Error(&'a SharedString),
}

/// What a file still being opened shows in place of a measure of progress,
/// which the app's opening does not report.
const OPENING: &str = "opening";

/// What a document being fetched shows before its first bytes arrive.
#[cfg(any(test, target_family = "wasm"))]
const FETCHING: &str = "fetching";

/// Why a file the app was handed but never settled did not open.
const LOST: &str = "did not finish opening";

impl Opening {
    /// `named`, each handed to the app to open.
    pub(crate) fn of<'a>(named: impl IntoIterator<Item = &'a Named>) -> Self {
        Self::labelled(named.into_iter().map(named_label))
    }

    /// Files of the labels `labels` gives, each handed to the app to open.
    pub(crate) fn labelled(labels: impl IntoIterator<Item = SharedString>) -> Self {
        Self(
            (labels.into_iter())
                .map(|label| OpeningFile::file(label, FileState::Opening))
                .collect(),
        )
    }

    /// Records every file handed over, but those `unread` names by place,
    /// with why.
    #[cfg(any(test, target_family = "wasm"))]
    pub(crate) fn read_out(&mut self, unread: Vec<(usize, SharedString)>) {
        for file in &mut self.0 {
            file.state = FileState::Opening;
        }
        for (file, reason) in unread {
            if let Some(file) = self.0.get_mut(file) {
                file.state = FileState::Failed(reason);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn new(files: Vec<OpeningFile>) -> Self {
        Self(files)
    }

    /// What is left to show once the app has opened what it could, with
    /// `failures` it did not, each on the line of the file it names among
    /// those still being opened; `None` where every file opened.
    pub(crate) fn settle(mut self, failures: Vec<Failure>) -> Option<Unopened> {
        let opening: Vec<usize> = (self.0.iter().enumerate())
            .filter(|(_, file)| matches!(file.state, FileState::Opening))
            .map(|(line, _)| line)
            .collect();
        for Failure { at, reason } in failures {
            if let Some(&line) = opening.get(at) {
                self.0[line].state = FileState::Failed(reason);
            }
        }
        self.unopened()
    }

    /// What is left to show where the app never settles the opening: every
    /// file still on its way failed.
    pub(crate) fn lose(mut self) -> Option<Unopened> {
        for file in &mut self.0 {
            if !matches!(file.state, FileState::Failed(_)) {
                file.state = FileState::Failed(LOST.into());
            }
        }
        self.unopened()
    }

    fn unopened(self) -> Option<Unopened> {
        let failed: Vec<Unopenable> = (self.0.into_iter())
            .filter(|file| !file.withdrawn)
            .filter_map(|file| match file.state {
                FileState::Failed(reason) => Some(Unopenable {
                    label: file.label,
                    reason,
                    fetched_from: file.fetched_from,
                }),
                _ => None,
            })
            .collect();
        (!failed.is_empty()).then_some(Unopened(failed))
    }

    fn shown(&self) -> impl Iterator<Item = &OpeningFile> {
        self.0.iter().filter(|file| !file.withdrawn)
    }

    /// `None` where every file is withdrawn.
    pub(crate) fn heading(&self) -> Option<String> {
        let counted = Counted::of(self.shown().map(|file| &file.fetched_from));
        (counted.count > 0).then(|| format!("Opening {}…", counted.text()))
    }

    /// Each file's label and state, in the order the files were named.
    pub(crate) fn lines(&self) -> Vec<(&SharedString, Shown<'_>)> {
        (self.shown())
            .map(|file| (&file.label, file.state.shown()))
            .collect()
    }

    /// Withdraws the documents fetched from `url`.
    #[cfg(any(test, target_family = "wasm"))]
    pub(crate) fn withdraw(&mut self, url: &Fetchable) {
        for file in &mut self.0 {
            if file.fetched_from.as_ref() == Some(url) {
                file.withdrawn = true;
            }
        }
    }
}

impl Unopened {
    pub(crate) fn heading(&self) -> String {
        unopened_heading(Counted::of(self.0.iter().map(|file| &file.fetched_from)))
    }

    /// Drops the documents fetched from `url`; `None` where none is left.
    #[cfg(any(test, target_family = "wasm"))]
    pub(crate) fn withdraw(mut self, url: &Fetchable) -> Option<Self> {
        self.0
            .retain(|file| file.fetched_from.as_ref() != Some(url));
        (!self.0.is_empty()).then_some(self)
    }

    /// Each file's label and why it did not open, in the order the files
    /// were named.
    pub(crate) fn lines(&self) -> Vec<(&SharedString, Shown<'_>)> {
        (self.0.iter())
            .map(|file| (&file.label, Shown::Error(&file.reason)))
            .collect()
    }
}

impl FileState {
    fn shown(&self) -> Shown<'_> {
        match self {
            #[cfg(any(test, all(target_family = "wasm", not(target_feature = "atomics"))))]
            Self::Reading { read, total } => {
                Shown::Plain(bviz_ui_components::byte_progress(*read, *total).into())
            }
            #[cfg(any(test, target_family = "wasm"))]
            Self::Fetching { read, total } => match (read, total) {
                (_, Some(total)) => {
                    Shown::Plain(bviz_ui_components::byte_progress(*read, *total).into())
                }
                (0, None) => Shown::Busy(FETCHING.into()),
                (read, None) => Shown::Busy(bviz_ui_components::byte_size(*read).into()),
            },
            Self::Opening => Shown::Busy(OPENING.into()),
            Self::Failed(reason) => Shown::Error(reason),
        }
    }
}

/// The heading of a note of `count` files that did not open.
pub(crate) fn unopened_heading(count: Counted) -> String {
    format!("Cannot open {}", count.text())
}

/// How many files a heading counts, and whether any was fetched by URL.
#[derive(Clone, Copy, Default)]
pub(crate) struct Counted {
    pub(crate) count: usize,
    pub(crate) any_fetched: bool,
}

impl Counted {
    fn of<'a>(fetched_from: impl IntoIterator<Item = &'a Option<Fetchable>>) -> Self {
        let mut counted = Self::default();
        for url in fetched_from {
            counted.count += 1;
            counted.any_fetched |= url.is_some();
        }
        counted
    }

    /// The files as a heading counts them: as documents where any is fetched
    /// by URL, as a file is a document too.
    fn text(self) -> String {
        let noun = if self.any_fetched { "document" } else { "file" };
        match self.count {
            1 => format!("1 {noun}"),
            count => format!("{count} {noun}s"),
        }
    }
}

/// What a window shows of files a browser is reading into memory.
#[cfg(any(test, all(target_family = "wasm", not(target_feature = "atomics"))))]
mod reading {
    use super::{FileState, Opening, OpeningFile};
    use gpui::SharedString;

    impl Opening {
        /// Files of the labels and sizes `files` gives, none read yet.
        pub(crate) fn reading(files: impl IntoIterator<Item = (SharedString, u64)>) -> Self {
            Self(
                (files.into_iter())
                    .map(|(label, total)| {
                        OpeningFile::file(label, FileState::Reading { read: 0, total })
                    })
                    .collect(),
            )
        }

        /// Records `read` bytes of the file at `file` read so far.
        pub(crate) fn read(&mut self, file: usize, read: u64) {
            if let Some(OpeningFile {
                state:
                    FileState::Reading {
                        read: so_far,
                        total,
                    },
                ..
            }) = self.0.get_mut(file)
            {
                *so_far = read.min(*total);
            }
        }
    }
}

/// What a window shows of documents being fetched by URL.
#[cfg(any(test, target_family = "wasm"))]
mod fetching {
    use super::{FileState, Opening, OpeningFile};
    use bviz_links::Fetchable;
    use gpui::SharedString;

    impl Opening {
        /// Documents of the labels and URLs `documents` gives, none fetched
        /// yet.
        pub(crate) fn fetching(
            documents: impl IntoIterator<Item = (SharedString, Fetchable)>,
        ) -> Self {
            Self(
                (documents.into_iter())
                    .map(|(label, url)| OpeningFile {
                        label,
                        state: FileState::Fetching {
                            read: 0,
                            total: None,
                        },
                        fetched_from: Some(url),
                        withdrawn: false,
                    })
                    .collect(),
            )
        }

        /// Records `read` bytes of the document at `document` fetched so far,
        /// of the `total` its response declares.
        #[cfg(any(test, not(target_feature = "atomics")))]
        pub(crate) fn fetched(&mut self, document: usize, read: u64, total: Option<u64>) {
            if let Some(OpeningFile {
                state: state @ FileState::Fetching { .. },
                ..
            }) = self.0.get_mut(document)
            {
                *state = FileState::Fetching { read, total };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn path(name: &str) -> Named {
        Named::Path(PathBuf::from("/out").join(name))
    }

    fn failed(label: &str, reason: &str) -> OpeningFile {
        OpeningFile::file(
            label.to_owned().into(),
            FileState::Failed(reason.to_owned().into()),
        )
    }

    fn texts(lines: Vec<(&SharedString, Shown<'_>)>) -> Vec<(String, String)> {
        (lines.into_iter())
            .map(|(label, shown)| {
                let shown = match shown {
                    Shown::Plain(text) => text.to_string(),
                    Shown::Busy(text) => text.to_string(),
                    Shown::Error(reason) => format!("error: {reason}"),
                };
                (label.to_string(), shown)
            })
            .collect()
    }

    #[test]
    fn a_heading_counts_one_file_in_the_singular() {
        assert_eq!(
            Opening::of(&[path("a.bep")]).heading().as_deref(),
            Some("Opening 1 file…")
        );
        let three = [path("a.bep"), path("b.pb"), path("c.profile.gz")];
        assert_eq!(
            Opening::of(&three).heading().as_deref(),
            Some("Opening 3 files…")
        );
    }

    #[test]
    fn a_file_being_opened_reads_by_its_name_with_no_figure() {
        let opening = Opening::of(&[path("build.bep")]);
        assert_eq!(
            texts(opening.lines()),
            [("build.bep".into(), "opening".into())]
        );
    }

    #[test]
    fn an_opening_every_file_of_which_opens_settles_to_nothing() {
        let opening = Opening::of(&[path("a.bep"), path("b.pb")]);
        assert!(opening.settle(Vec::new()).is_none());
    }

    #[test]
    fn a_settled_opening_keeps_only_its_failures_in_the_order_named() {
        let opening = Opening::new(vec![
            OpeningFile::file("a.bep".into(), FileState::Opening),
            failed("b.pb", "unreadable"),
            OpeningFile::file("c.log".into(), FileState::Opening),
        ]);
        let unopened = opening
            .settle(vec![Failure::new(0, "no such file")])
            .expect("two files failed");
        assert_eq!(unopened.heading(), "Cannot open 2 files");
        assert_eq!(
            texts(unopened.lines()),
            [
                ("a.bep".into(), "error: no such file".into()),
                ("b.pb".into(), "error: unreadable".into()),
            ]
        );
    }

    #[test]
    fn a_failure_lands_on_the_line_of_the_file_at_its_place_among_those_opening() {
        let opening = Opening::new(vec![
            failed("a.pb", "unreadable"),
            OpeningFile::file("b.pb".into(), FileState::Opening),
            OpeningFile::file("c.pb".into(), FileState::Opening),
        ]);
        let unopened = opening
            .settle(vec![Failure::new(1, "no such file")])
            .expect("two files failed");
        assert_eq!(
            texts(unopened.lines()),
            [
                ("a.pb".into(), "error: unreadable".into()),
                ("c.pb".into(), "error: no such file".into()),
            ]
        );
    }

    #[test]
    fn failures_of_files_sharing_a_label_keep_the_order_of_the_files() {
        let opening = Opening::of(&[path("a.pb"), path("a.pb")]);
        let failures = vec![Failure::new(1, "second"), Failure::new(0, "first")];
        let unopened = opening.settle(failures).expect("both failed");
        assert_eq!(
            texts(unopened.lines()),
            [
                ("a.pb".into(), "error: first".into()),
                ("a.pb".into(), "error: second".into()),
            ]
        );
    }

    #[test]
    fn a_lost_opening_fails_every_file_still_on_its_way() {
        let opening = Opening::new(vec![
            failed("a.bep", "unreadable"),
            OpeningFile::file("b.pb".into(), FileState::Opening),
            OpeningFile::file("c.pb".into(), FileState::Reading { read: 0, total: 1 }),
        ]);
        let unopened = opening.lose().expect("every file failed");
        assert_eq!(
            texts(unopened.lines()),
            [
                ("a.bep".into(), "error: unreadable".into()),
                ("b.pb".into(), "error: did not finish opening".into()),
                ("c.pb".into(), "error: did not finish opening".into()),
            ]
        );
    }

    const MB: u64 = 1_000_000;

    fn url(name: &str) -> Fetchable {
        let url = url::Url::parse(&format!("https://ci.example/{name}")).unwrap();
        Fetchable::new(url).unwrap()
    }

    fn fetched(name: &str) -> (SharedString, Fetchable) {
        (name.to_owned().into(), url(name))
    }

    #[test]
    fn a_heading_counts_documents_where_any_is_fetched_by_url() {
        let fetching = Opening::fetching([fetched("a.bep")]);
        assert_eq!(fetching.heading().as_deref(), Some("Opening 1 document…"));
        let mixed = Opening::new(vec![
            OpeningFile::file("a.bep".into(), FileState::Opening),
            OpeningFile {
                fetched_from: Some(url("b.pb")),
                ..OpeningFile::file("b.pb".into(), FileState::Opening)
            },
        ]);
        assert_eq!(mixed.heading().as_deref(), Some("Opening 2 documents…"));
        let unopened = mixed.lose().expect("both failed");
        assert_eq!(unopened.heading(), "Cannot open 2 documents");
    }

    #[test]
    fn a_withdrawn_document_is_neither_shown_nor_left_unopened() {
        let mut opening = Opening::fetching(["a.bep", "b.pb"].map(fetched));
        opening.withdraw(&url("a.bep"));
        assert_eq!(texts(opening.lines()), [("b.pb".into(), "fetching".into())]);
        assert_eq!(opening.heading().as_deref(), Some("Opening 1 document…"));
        opening.read_out(Vec::new());
        let unopened = (opening.settle(vec![Failure::new(1, "unreadable")]))
            .expect("the document not withdrawn failed");
        assert_eq!(
            texts(unopened.lines()),
            [("b.pb".into(), "error: unreadable".into())]
        );
        assert!(unopened.withdraw(&url("b.pb")).is_none());
        let mut gone = Opening::fetching([fetched("a.bep")]);
        gone.withdraw(&url("a.bep"));
        assert_eq!(gone.heading(), None);
        assert!(gone.lose().is_none());
    }

    #[test]
    fn a_file_being_read_shows_how_much_of_it_is_read() {
        let mut opening = Opening::reading([("a.bep".into(), 48 * MB), ("b.pb".into(), 1000)]);
        opening.read(0, 16 * MB);
        opening.read(1, 4096);
        assert_eq!(
            texts(opening.lines()),
            [
                ("a.bep".into(), "16.0 of 48.0 MB".into()),
                ("b.pb".into(), "1.0 of 1.0 KB".into()),
            ]
        );
    }

    #[test]
    fn a_document_being_fetched_shows_what_is_fetched_of_what_is_declared() {
        let mut opening = Opening::fetching(["a.bep", "b.pb", "c.log"].map(fetched));
        opening.fetched(0, 16 * MB, Some(48 * MB));
        opening.fetched(1, 3 * MB, None);
        assert_eq!(
            texts(opening.lines()),
            [
                ("a.bep".into(), "16.0 of 48.0 MB".into()),
                ("b.pb".into(), "3.0 MB".into()),
                ("c.log".into(), "fetching".into()),
            ]
        );
        opening.read_out(vec![(2, "the server answered with HTTP status 404".into())]);
        assert_eq!(
            texts(opening.lines()),
            [
                ("a.bep".into(), "opening".into()),
                ("b.pb".into(), "opening".into()),
                (
                    "c.log".into(),
                    "error: the server answered with HTTP status 404".into()
                ),
            ]
        );
    }

    #[test]
    fn a_file_read_out_is_opening_and_one_unread_failed() {
        let mut opening = Opening::reading([("a.bep".into(), MB), ("b.pb".into(), MB)]);
        opening.read_out(vec![(1, "too large".into())]);
        assert_eq!(
            texts(opening.lines()),
            [
                ("a.bep".into(), "opening".into()),
                ("b.pb".into(), "error: too large".into()),
            ]
        );
        let unopened = opening.settle(Vec::new()).expect("one file failed");
        assert_eq!(unopened.heading(), "Cannot open 1 file");
    }
}
