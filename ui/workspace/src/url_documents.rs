//! Documents a window fetches by URL and opens as it opens files named to it.

#[cfg(any(test, target_family = "wasm"))]
use crate::opening::{Counted, unopened_heading};
use bviz_links::Fetchable;
use bviz_links::fetch::Credentials;
#[cfg(any(test, target_family = "wasm"))]
use bviz_links::fetch::FetchError;
use bviz_sniff::Kind;
#[cfg(any(test, target_family = "wasm"))]
use bviz_ui_components::byte_size;
#[cfg(any(test, target_family = "wasm"))]
use gpui::Global;
#[cfg(any(test, target_family = "wasm"))]
use gpui::SharedString;

/// A document to fetch by URL and open into a window.
#[derive(Clone, Debug)]
pub struct UrlDocument {
    /// What the document holds, where its link names it; its head tells
    /// where not.
    pub kind: Option<Kind>,
    /// What the window calls the document.
    pub name: String,
    pub url: Fetchable,
    pub credentials: Credentials,
    /// The most bytes bviz fetches of the document, unless the user has
    /// raised the session's limit past it.
    pub max_bytes: u64,
}

impl UrlDocument {
    /// The document at `url`, called by its [`Fetchable::name`], its kind
    /// told from its head.
    pub fn new(url: Fetchable, credentials: Credentials, max_bytes: u64) -> Self {
        Self {
            kind: None,
            name: url.name(),
            url,
            credentials,
            max_bytes,
        }
    }

    /// The most bytes to fetch of the document in a session of `limit`.
    #[cfg(any(test, target_family = "wasm"))]
    pub(crate) fn max_bytes_within(&self, limit: &FetchLimit) -> u64 {
        self.max_bytes.max(limit.0)
    }
}

#[cfg(any(test, target_family = "wasm"))]
/// The most bytes the session fetches of any document, which its user raises
/// past a document's own most to fetch a larger one. It lasts the session
/// alone.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FetchLimit(u64);

#[cfg(any(test, target_family = "wasm"))]
impl Global for FetchLimit {}

#[cfg(any(test, target_family = "wasm"))]
impl FetchLimit {
    pub(crate) fn raise_to(&mut self, bytes: u64) {
        self.0 = self.0.max(bytes);
    }
}

#[cfg(any(test, target_family = "wasm"))]
/// The most bytes a wasm32 memory addresses, past which no document fits the
/// browser build.
const ADDRESSABLE_BYTES: u64 = 1 << u32::BITS;

#[cfg(any(test, target_family = "wasm"))]
/// The limit that fetches a document [`FetchError::TooLarge`] found to hold
/// more than `max` bytes, `declared` where its response declares how many:
/// the power of two at or past that, or twice `max` where it is unknown, at
/// most [`ADDRESSABLE_BYTES`]. `None` where no such limit is past `max`, or
/// the document declares more than it.
pub(crate) fn raised_limit(declared: Option<u64>, max: u64) -> Option<u64> {
    let raised = match declared {
        Some(declared) if declared > ADDRESSABLE_BYTES => return None,
        Some(declared) => declared.next_power_of_two(),
        None => max.saturating_mul(2).min(ADDRESSABLE_BYTES),
    };
    (raised > max).then_some(raised)
}

#[cfg(any(test, target_family = "wasm"))]
/// Why a document did not open, as the window says it.
pub(crate) fn fetch_failure(error: &FetchError) -> String {
    match *error {
        FetchError::TooLarge { declared, max } => {
            bviz_links::fetch::too_large(declared, max, byte_size)
        }
        ref error => error.to_string(),
    }
}

#[cfg(any(test, target_family = "wasm"))]
/// Documents too large to fetch within their most, which the user may fetch
/// again with the session's limit raised. Holds at least one.
pub(crate) struct Oversize(Vec<TooLarge>);

#[cfg(any(test, target_family = "wasm"))]
struct TooLarge {
    document: UrlDocument,
    label: SharedString,
    reason: SharedString,
    /// The limit that fetches it.
    raise_to: u64,
}

#[cfg(any(test, target_family = "wasm"))]
impl Oversize {
    /// Those of `found`, each with the declared size and the most it was
    /// fetched with, that a [`raised_limit`] fetches; `None` where none is.
    pub(crate) fn of(found: Vec<(UrlDocument, Option<u64>, u64)>) -> Option<Self> {
        let documents: Vec<TooLarge> = (found.into_iter())
            .filter_map(|(document, declared, max)| {
                Some(TooLarge {
                    label: document.name.clone().into(),
                    reason: fetch_failure(&FetchError::TooLarge { declared, max }).into(),
                    raise_to: raised_limit(declared, max)?,
                    document,
                })
            })
            .collect();
        (!documents.is_empty()).then_some(Self(documents))
    }

    pub(crate) fn heading(&self) -> String {
        unopened_heading(Counted {
            count: self.0.len(),
            any_fetched: true,
        })
    }

    /// Each document's label and why it did not open.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (&SharedString, &SharedString)> {
        (self.0.iter()).map(|too_large| (&too_large.label, &too_large.reason))
    }

    fn raise_to(&self) -> u64 {
        (self.0.iter())
            .map(|too_large| too_large.raise_to)
            .max()
            .unwrap_or_default()
    }

    /// What the control fetching the documents again says it does.
    pub(crate) fn retry_label(&self) -> String {
        format!(
            "raise the limit to {} and retry",
            byte_size(self.raise_to())
        )
    }

    /// The documents to fetch again, and the limit to raise the session's to.
    pub(crate) fn retry(self) -> (Vec<UrlDocument>, u64) {
        let raise_to = self.raise_to();
        let documents = self.0.into_iter().map(|too_large| too_large.document);
        (documents.collect(), raise_to)
    }

    /// The URLs its documents are asked for at.
    #[cfg(target_family = "wasm")]
    pub(crate) fn urls(&self) -> impl Iterator<Item = &Fetchable> {
        self.0.iter().map(|too_large| &too_large.document.url)
    }

    /// Drops the documents fetched from `url`; `None` where none is left.
    pub(crate) fn withdraw(mut self, url: &Fetchable) -> Option<Self> {
        self.0.retain(|too_large| too_large.document.url != *url);
        (!self.0.is_empty()).then_some(self)
    }
}

/// What cancels the fetch of a document.
#[cfg(any(test, all(target_family = "wasm", target_feature = "atomics")))]
pub(crate) trait Cancel: PartialEq {
    fn cancel(&self);
}

#[cfg(all(target_family = "wasm", target_feature = "atomics"))]
impl Cancel for bviz_ui_web::Cancel {
    fn cancel(&self) {
        bviz_ui_web::Cancel::cancel(self);
    }
}

/// What cancels the fetch of each document bviz's threads are reading as it
/// is fetched, by the file it is read from, so that closing the documents read
/// from it ends its fetch and fails the reads waiting on it.
#[cfg(any(test, all(target_family = "wasm", target_feature = "atomics")))]
pub(crate) struct Fetches<C>(std::collections::HashMap<crate::FileIdentity, Vec<C>>);

#[cfg(any(test, all(target_family = "wasm", target_feature = "atomics")))]
impl<C> Default for Fetches<C> {
    fn default() -> Self {
        Self(Default::default())
    }
}

/// The fetches of the session's documents.
#[cfg(all(target_family = "wasm", target_feature = "atomics"))]
pub(crate) type UrlFetches = Fetches<bviz_ui_web::Cancel>;

#[cfg(all(target_family = "wasm", target_feature = "atomics"))]
impl Global for UrlFetches {}

#[cfg(any(test, all(target_family = "wasm", target_feature = "atomics")))]
impl<C: Cancel> Fetches<C> {
    pub(crate) fn hold(&mut self, read_from: crate::FileIdentity, cancel: C) {
        self.0.entry(read_from).or_default().push(cancel);
    }

    /// Lets go of `cancel`, held for a fetch of `read_from` whose read has
    /// ended.
    pub(crate) fn release(&mut self, read_from: &crate::FileIdentity, cancel: &C) {
        if let Some(held) = self.0.get_mut(read_from) {
            held.retain(|other| other != cancel);
            if held.is_empty() {
                self.0.remove(read_from);
            }
        }
    }

    /// Cancels every fetch of the file `read_from`, which then reads no
    /// further.
    pub(crate) fn cancel(&mut self, read_from: &crate::FileIdentity) {
        for cancel in self.0.remove(read_from).into_iter().flatten() {
            cancel.cancel();
        }
    }
}

/// A document read once, in order, by bviz's threads, which tells the window
/// thread where the read finds it holds more than it may.
#[cfg(any(test, all(target_family = "wasm", target_feature = "atomics")))]
pub(crate) mod watched {
    use super::fetch_failure;
    use bviz_input::{Named, ReadAt};
    use bviz_links::fetch::FetchError;
    use std::future::Future;
    use std::io::{self, Read};
    use std::pin::Pin;
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::task::{Context, Poll, Waker};

    /// How a read of a watched document ended, once it has.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum Ended {
        /// The read found the document holds more than `max` bytes.
        TooLarge { max: u64 },
        /// The reader was dropped without finding that.
        Dropped,
    }

    #[derive(Default)]
    struct Watch {
        ended: Option<Ended>,
        waker: Option<Waker>,
    }

    /// Resolves to how the read of the document [`watch`] watches ended.
    pub(crate) struct Ending(Arc<Mutex<Watch>>);

    /// `file`, read through a source that resolves the [`Ending`] returned
    /// as the read ends, and tells the reader why a document too large failed
    /// as the window does; given back as it is where it is held whole, read
    /// through nothing.
    pub(crate) fn watch(file: Named) -> Result<(Named, Ending), Named> {
        let watch = Arc::new(Mutex::new(Watch::default()));
        let ending = Ending(Arc::clone(&watch));
        let file = match file {
            Named::Stream { name, reader, size } => Named::Stream {
                name,
                reader: Box::new(Watched { reader, watch }),
                size,
            },
            Named::Seekable { name, source, size } => Named::Seekable {
                name,
                source: Box::new(Watched {
                    reader: source,
                    watch,
                }),
                size,
            },
            whole @ (Named::Path(_) | Named::Memory { .. }) => return Err(whole),
        };
        Ok((file, ending))
    }

    struct Watched<R: ?Sized> {
        reader: Box<R>,
        watch: Arc<Mutex<Watch>>,
    }

    fn lock(watch: &Mutex<Watch>) -> MutexGuard<'_, Watch> {
        watch
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    impl<R: ?Sized> Watched<R> {
        fn end(&self, ended: Ended) {
            let mut watch = lock(&self.watch);
            if watch.ended.is_none() {
                watch.ended = Some(ended);
                if let Some(waker) = watch.waker.take() {
                    waker.wake();
                }
            }
        }

        /// `error`, which a read met, as the reader is told of it.
        fn failed(&self, error: io::Error) -> io::Error {
            let too_large = match error.get_ref().and_then(|inner| inner.downcast_ref()) {
                Some(fetch @ &FetchError::TooLarge { max, .. }) => {
                    Some((max, fetch_failure(fetch)))
                }
                _ => None,
            };
            match too_large {
                Some((max, failure)) => {
                    self.end(Ended::TooLarge { max });
                    io::Error::other(failure)
                }
                None => error,
            }
        }
    }

    impl Read for Watched<dyn Read + Send + Sync> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.reader.read(buf).map_err(|error| self.failed(error))
        }
    }

    impl ReadAt for Watched<dyn ReadAt> {
        fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
            (self.reader.read_at(buf, offset)).map_err(|error| self.failed(error))
        }
    }

    impl<R: ?Sized> Drop for Watched<R> {
        fn drop(&mut self) {
            self.end(Ended::Dropped);
        }
    }

    impl Future for Ending {
        type Output = Ended;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Ended> {
            let mut watch = lock(&self.0);
            match watch.ended {
                Some(ended) => Poll::Ready(ended),
                None => {
                    watch.waker = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        }
    }

    #[cfg(test)]
    impl Ending {
        pub(crate) fn ended(&self) -> Option<Ended> {
            lock(&self.0).ended
        }
    }
}

#[cfg(test)]
mod tests {
    use super::watched::{Ended, Ending, watch};
    use super::*;
    use bviz_input::{Named, ReadAt};
    use std::io::{self, Read};
    use url::Url;

    const GB: u64 = 1_000_000_000;

    fn document(name: &str) -> UrlDocument {
        let url = Url::parse(&format!("https://ci.example/runs/1/{name}")).unwrap();
        UrlDocument::new(Fetchable::new(url).unwrap(), Credentials::Omit, GB)
    }

    /// A cancel numbered `0`, which counts its cancels in `1`.
    #[derive(PartialEq)]
    struct Counted(u32, std::rc::Rc<std::cell::Cell<u32>>);

    impl Cancel for Counted {
        fn cancel(&self) {
            self.1.set(self.1.get() + 1);
        }
    }

    #[test]
    fn a_fetch_whose_read_ended_is_no_longer_held_or_cancelled() {
        let file = crate::FileIdentity::Url(document("a.bep").url);
        let (first, second) = (Default::default(), Default::default());
        let mut fetches = Fetches::default();
        fetches.hold(file.clone(), Counted(1, std::rc::Rc::clone(&first)));
        fetches.hold(file.clone(), Counted(2, std::rc::Rc::clone(&second)));
        fetches.release(&file, &Counted(1, std::rc::Rc::clone(&first)));
        fetches.cancel(&file);
        assert_eq!((first.get(), second.get()), (0, 1));
        fetches.hold(file.clone(), Counted(3, std::rc::Rc::clone(&first)));
        fetches.release(&file, &Counted(3, std::rc::Rc::clone(&first)));
        assert!(fetches.0.is_empty());
    }

    #[test]
    fn a_document_is_called_by_its_url_until_named() {
        assert_eq!(document("build.profile.gz").name, "build.profile.gz");
    }

    #[test]
    fn a_raised_limit_fetches_past_a_documents_own_most() {
        let document = document("a.bep");
        let mut limit = FetchLimit::default();
        assert_eq!(document.max_bytes_within(&limit), GB);
        limit.raise_to(4 * GB);
        limit.raise_to(2 * GB);
        assert_eq!(document.max_bytes_within(&limit), 4 * GB);
    }

    #[test]
    fn a_limit_is_raised_to_the_power_of_two_past_the_size_or_doubled() {
        assert_eq!(raised_limit(Some(1_500_000_000), GB), Some(1 << 31));
        assert_eq!(raised_limit(Some(1 << 31), GB), Some(1 << 31));
        assert_eq!(raised_limit(None, GB), Some(2 * GB));
    }

    #[test]
    fn a_limit_is_raised_no_further_than_the_browser_build_holds() {
        assert_eq!(raised_limit(Some(3 * GB), GB), Some(ADDRESSABLE_BYTES));
        assert_eq!(
            raised_limit(Some(ADDRESSABLE_BYTES), GB),
            Some(ADDRESSABLE_BYTES)
        );
        assert_eq!(raised_limit(None, 3 * GB), Some(ADDRESSABLE_BYTES));
        for declared in [ADDRESSABLE_BYTES + 1, u64::MAX] {
            assert_eq!(raised_limit(Some(declared), GB), None, "{declared}");
        }
        assert_eq!(raised_limit(None, ADDRESSABLE_BYTES), None);
        assert_eq!(raised_limit(None, u64::MAX), None);
        assert_eq!(raised_limit(Some(GB), ADDRESSABLE_BYTES), None);
    }

    #[test]
    fn a_document_too_large_is_told_in_sizes_that_read() {
        let declared = FetchError::TooLarge {
            declared: Some(1_500_000_000),
            max: 1 << 30,
        };
        assert_eq!(
            fetch_failure(&declared),
            "the document is 1.5 GB, over the fetch limit of 1.1 GB"
        );
        let found = FetchError::TooLarge {
            declared: None,
            max: 48_000_000,
        };
        assert_eq!(
            fetch_failure(&found),
            "the document is larger than the fetch limit of 48.0 MB"
        );
        assert_eq!(
            fetch_failure(&FetchError::Status(404)),
            FetchError::Status(404).to_string()
        );
    }

    #[test]
    fn documents_too_large_are_fetched_again_within_the_highest_limit() {
        assert!(Oversize::of(Vec::new()).is_none());
        let one = Oversize::of(vec![(document("a.bep"), Some(1_500_000_000), GB)]).unwrap();
        assert_eq!(one.heading(), "Cannot open 1 document");
        let lines: Vec<_> = (one.lines())
            .map(|(label, reason)| (label.to_string(), reason.to_string()))
            .collect();
        assert_eq!(
            lines,
            [(
                "a.bep".to_owned(),
                "the document is 1.5 GB, over the fetch limit of 1.0 GB".to_owned()
            )]
        );
        assert_eq!(one.retry_label(), "raise the limit to 2.1 GB and retry");
        let two = Oversize::of(vec![
            (document("a.bep"), Some(1_500_000_000), GB),
            (document("b.pb"), None, 3 * GB),
        ])
        .unwrap();
        assert_eq!(two.heading(), "Cannot open 2 documents");
        let two = two.withdraw(&document("c.log").url).unwrap();
        let (documents, raise_to) = two.retry();
        assert_eq!(raise_to, ADDRESSABLE_BYTES);
        let names: Vec<_> = documents
            .iter()
            .map(|document| &document.name[..])
            .collect();
        assert_eq!(names, ["a.bep", "b.pb"]);
    }

    #[test]
    fn a_document_withdrawn_is_no_longer_fetched_again() {
        let two = Oversize::of(vec![
            (document("a.bep"), None, 3 * GB),
            (document("b.pb"), Some(1_500_000_000), GB),
        ])
        .unwrap();
        let one = two.withdraw(&document("a.bep").url).unwrap();
        let (documents, raise_to) = one.retry();
        let names: Vec<_> = (documents.iter())
            .map(|document| &document.name[..])
            .collect();
        assert_eq!((names, raise_to), (vec!["b.pb"], 1 << 31));
        let one = Oversize::of(vec![(document("a.bep"), None, GB)]).unwrap();
        assert!(one.withdraw(&document("a.bep").url).is_none());
    }

    #[test]
    fn a_document_no_limit_fetches_is_not_offered_again() {
        let beyond = (document("a.bep"), Some(ADDRESSABLE_BYTES + 1), GB);
        assert!(Oversize::of(vec![beyond.clone()]).is_none());
        let one = Oversize::of(vec![beyond, (document("b.pb"), None, GB)]).unwrap();
        assert_eq!(one.retry_label(), "raise the limit to 2.0 GB and retry");
    }

    /// Reads `served`, then fails as `failure` does.
    struct Failing {
        served: &'static [u8],
        failure: fn() -> io::Error,
    }

    impl Read for Failing {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.served.is_empty() {
                return Err((self.failure)());
            }
            self.served.read(buf)
        }
    }

    fn read_whole(reader: &mut dyn Read) -> io::Result<Vec<u8>> {
        let mut read = Vec::new();
        reader.read_to_end(&mut read).map(|_| read)
    }

    fn watch_stream(failing: Failing) -> (Box<dyn Read + Send + Sync>, Ending) {
        let file = Named::Stream {
            name: "a.bep".into(),
            reader: Box::new(failing),
            size: None,
        };
        match watch(file) {
            Ok((Named::Stream { reader, .. }, ending)) => (reader, ending),
            _ => panic!("a stream is watched as a stream"),
        }
    }

    #[test]
    fn a_read_past_the_most_ends_the_watch_and_reads_as_the_window_says_it() {
        let failing = Failing {
            served: b"head",
            failure: || {
                io::Error::other(FetchError::TooLarge {
                    declared: None,
                    max: 4000,
                })
            },
        };
        let (mut reader, ending) = watch_stream(failing);
        let error = read_whole(&mut reader).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the document is larger than the fetch limit of 4.0 KB"
        );
        assert_eq!(ending.ended(), Some(Ended::TooLarge { max: 4000 }));
        drop(reader);
        assert_eq!(ending.ended(), Some(Ended::TooLarge { max: 4000 }));
    }

    #[test]
    fn another_failure_passes_through_and_the_watch_ends_with_the_reader() {
        let failing = Failing {
            served: b"",
            failure: || io::Error::other(FetchError::Stalled),
        };
        let (mut reader, ending) = watch_stream(failing);
        let error = read_whole(&mut reader).unwrap_err();
        assert_eq!(error.to_string(), FetchError::Stalled.to_string());
        assert_eq!(ending.ended(), None);
        drop(reader);
        assert_eq!(ending.ended(), Some(Ended::Dropped));
    }

    struct TooLargeAt;

    impl ReadAt for TooLargeAt {
        fn read_at(&self, _: &mut [u8], _: u64) -> io::Result<usize> {
            Err(io::Error::other(FetchError::TooLarge {
                declared: None,
                max: 4000,
            }))
        }
    }

    fn watch_too_large_at() -> (Box<dyn ReadAt>, Ending) {
        let file = Named::Seekable {
            name: "a.profile.gz".into(),
            source: Box::new(TooLargeAt),
            size: 8000,
        };
        match watch(file) {
            Ok((Named::Seekable { source, .. }, ending)) => (source, ending),
            _ => panic!("a seekable document is watched as one"),
        }
    }

    #[test]
    fn a_seekable_documents_watch_ends_with_its_source() {
        let (source, ending) = watch_too_large_at();
        assert_eq!(ending.ended(), None);
        drop(source);
        assert_eq!(ending.ended(), Some(Ended::Dropped));
    }

    #[test]
    fn a_seekable_document_read_past_the_most_ends_the_watch() {
        let (source, ending) = watch_too_large_at();
        source.read_at(&mut [0; 4], 0).unwrap_err();
        assert_eq!(ending.ended(), Some(Ended::TooLarge { max: 4000 }));
    }

    #[test]
    fn a_document_held_whole_is_not_watched() {
        let file = Named::Memory {
            name: "a.bep".into(),
            bytes: Vec::new(),
        };
        assert!(matches!(watch(file), Err(Named::Memory { .. })));
    }
}
