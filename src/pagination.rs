//! Auto-pagination.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;
use futures_util::StreamExt;

use crate::error::Result;
use crate::response::Response;
use crate::types::{Identified, List};

/// Every item of a paginated list, fetching pages as it goes (`?after=<last id>` while `has_more`).
///
/// A [`Stream`] of `Result<T>`: an error ends it. Use it with `futures::StreamExt`/`TryStreamExt`, or with
/// [`Paginator::next`]:
///
/// ```no_run
/// # async fn run(client: isent::Client) -> isent::Result<()> {
/// use isent::ListEmailsParams;
///
/// let mut emails = client.emails().iterate(ListEmailsParams::default().limit(100));
/// while let Some(email) = emails.next().await {
///     println!("{}", email?.subject);
/// }
/// # Ok(()) }
/// ```
#[must_use = "a paginator does nothing until polled"]
pub struct Paginator<T> {
    inner: Pin<Box<dyn Stream<Item = Result<T>> + Send>>,
}

impl<T> std::fmt::Debug for Paginator<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paginator").finish_non_exhaustive()
    }
}

impl<T> Paginator<T> {
    /// The next item, fetching the next page when needed; `None` at the end.
    pub async fn next(&mut self) -> Option<Result<T>> {
        StreamExt::next(self).await
    }
}

impl<T> Stream for Paginator<T> {
    type Item = Result<T>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.inner.as_mut().poll_next(cx)
    }
}

struct State<T, F> {
    fetch: F,
    buffer: VecDeque<T>,
    /// The cursor of the next page; `None` when there is none.
    next: Option<Option<String>>,
}

pub(crate) fn paginate<T, F, Fut>(after: Option<String>, fetch: F) -> Paginator<T>
where
    T: Identified + Send + 'static,
    F: FnMut(Option<String>) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Response<List<T>>>> + Send + 'static,
{
    let state = State { fetch, buffer: VecDeque::new(), next: Some(after) };
    let stream = futures_util::stream::unfold(state, |mut state| async move {
        loop {
            if let Some(item) = state.buffer.pop_front() {
                return Some((Ok(item), state));
            }
            let cursor = state.next.take()?;
            match (state.fetch)(cursor).await {
                Err(error) => return Some((Err(error), state)),
                Ok(page) => {
                    let page = page.into_data();
                    if page.has_more {
                        state.next = page.data.last().map(|last| Some(last.id().to_owned()));
                    }
                    state.buffer.extend(page.data);
                }
            }
        }
    });
    Paginator { inner: Box::pin(stream) }
}
