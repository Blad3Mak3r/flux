use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use xhape_project::graph::Library;
use xhape_render::Time;
use xhape_video::{GroupLook, Shown};

const KEEP: Duration = Duration::from_millis(250);

pub(crate) struct GraphFrame {
    pub shown: Vec<Shown>,
    pub looks: Vec<GroupLook>,
    pub routes: Vec<super::grid::RouteLook>,
    pub vj: Arc<xhape_project::vj::Vj>,
    pub time: Time,
    pub size: (u32, u32),
}

#[derive(Default)]
pub(crate) struct GraphFeed(Mutex<Feed>);

#[derive(Default)]
struct Feed {
    requested: Option<Instant>,
    latest: Option<(Instant, u64, Arc<GraphFrame>)>,
}

impl GraphFeed {
    /// Tap already decoded inputs without making the show wait for the graph editor.
    pub(super) fn publish(&self, revision: u64, frame: impl FnOnce() -> GraphFrame) {
        if let Ok(mut feed) = self.0.try_lock() {
            let now = Instant::now();
            if feed
                .requested
                .is_some_and(|at| now.duration_since(at) < KEEP)
            {
                if feed.latest.as_ref().is_none_or(|(at, rev, _)| {
                    *rev != revision || now.duration_since(*at) >= Duration::from_millis(25)
                }) {
                    feed.latest = Some((now, revision, Arc::new(frame())));
                }
            } else {
                feed.latest = None;
            }
        }
    }

    pub(crate) fn sample(&self, revision: u64) -> Option<Arc<GraphFrame>> {
        let mut feed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        feed.requested = Some(Instant::now());
        feed.latest
            .as_ref()
            .filter(|(at, rev, _)| *rev == revision && at.elapsed() < KEEP)
            .map(|(_, _, frame)| Arc::clone(frame))
    }
}

impl GraphFrame {
    pub(crate) fn graphs(&self) -> &Library {
        &self.vj.graphs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_should_only_read_fresh_frames_from_its_project_revision() {
        let feed = GraphFeed::default();
        let make_frame = || GraphFrame {
            routes: Vec::new(),
            shown: Vec::new(),
            looks: Vec::new(),
            vj: Arc::new(Default::default()),
            time: Time::default(),
            size: (384, 216),
        };
        feed.publish(2, || panic!("the editor did not request a frame"));
        assert!(feed.sample(2).is_none());
        feed.publish(2, make_frame);
        assert!(feed.sample(2).is_some());
        assert!(feed.sample(3).is_none());
        feed.0.lock().unwrap().latest.as_mut().unwrap().0 = Instant::now() - KEEP;
        assert!(feed.sample(2).is_none());
    }
}
