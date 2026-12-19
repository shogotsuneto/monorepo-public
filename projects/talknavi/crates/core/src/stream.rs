//! The line stream: the join between the parts (specs/014-talknavi-transcript/contracts/parts.md).
//!
//! The recognition side publishes lines; any number of subscribers each receive every line
//! published after they subscribed, in order. The window and the transcript file are subscribers; a
//! later feature is another, and needs nothing from capture or recognition.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use crate::line::TranscriptLine;

#[derive(Clone, Default)]
pub struct LineStream {
    subscribers: Arc<Mutex<Vec<Sender<TranscriptLine>>>>,
}

impl LineStream {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends the line to every subscriber. Never blocks: each subscriber has its own unbounded
    /// queue, and one that has gone is forgotten.
    pub fn publish(&self, line: TranscriptLine) {
        let mut subscribers = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        subscribers.retain(|subscriber| subscriber.send(line.clone()).is_ok());
    }

    /// Every line published after this call, in order. Dropping the receiver unsubscribes.
    pub fn subscribe(&self) -> Receiver<TranscriptLine> {
        let (sender, receiver) = channel();
        self.subscribers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(sender);
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Speaker;
    use time::OffsetDateTime;

    fn line(n: u64) -> TranscriptLine {
        TranscriptLine::new(
            OffsetDateTime::UNIX_EPOCH,
            Speaker::Me,
            &format!("line {n}"),
            n,
        )
        .unwrap()
    }

    #[test]
    fn two_subscribers_each_receive_every_line_in_order() {
        let stream = LineStream::new();
        let first = stream.subscribe();
        let second = stream.subscribe();
        for n in 1..=3 {
            stream.publish(line(n));
        }
        for subscriber in [first, second] {
            let got: Vec<u64> = subscriber.try_iter().map(|l| l.sequence).collect();
            assert_eq!(got, vec![1, 2, 3]);
        }
    }

    #[test]
    fn a_subscriber_receives_only_what_is_published_after_it_subscribed() {
        let stream = LineStream::new();
        stream.publish(line(1));
        let late = stream.subscribe();
        stream.publish(line(2));
        assert_eq!(
            late.try_iter().map(|l| l.sequence).collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn a_gone_or_slow_subscriber_blocks_nobody() {
        let stream = LineStream::new();
        let gone = stream.subscribe();
        let slow = stream.subscribe(); // never read until the end
        let reader = stream.subscribe();
        drop(gone);
        for n in 1..=1000 {
            stream.publish(line(n));
        }
        assert_eq!(reader.try_iter().count(), 1000);
        assert_eq!(slow.try_iter().count(), 1000);
    }
}
