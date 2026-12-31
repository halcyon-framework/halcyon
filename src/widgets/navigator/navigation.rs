//! Caller-owned navigation testimony and the dedicated intent output under HAL310 §22.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use crate::model::navigation_host::{NavigationControlProjection, NavigationIntent};

use super::data_source::NavigatorDataSourceHandle;

/// One binding's queue of semantic requests for application-owned guard execution.
///
/// Give each Navigator binding its own sink. Drain it through the explicitly bound
/// navigation context. Replacing or clearing that binding discards undrained requests.
/// Observational Navigator events must not be translated into another navigation request.
pub type NavigatorNavigationSink = Rc<RefCell<VecDeque<NavigationIntent>>>;

/// Creates an empty, dedicated Navigator navigation sink.
pub fn navigator_navigation_sink() -> NavigatorNavigationSink {
    Rc::new(RefCell::new(VecDeque::new()))
}

/// A coherent committed host projection and its application-resolved source.
///
/// Resolve the source before committing the destination, then install this complete
/// value in the same serialized UI mutation boundary. A denied or uncommitted request
/// supplies no new projection. The complete current entry, including parameters and
/// restoration key, is retained independently of rendering and selection.
#[derive(Clone)]
pub struct NavigatorLocationProjection {
    pub(crate) navigation: NavigationControlProjection,
    pub(crate) source:     NavigatorDataSourceHandle,
}

impl NavigatorLocationProjection {
    /// Couples one coherent host snapshot to the source resolved for its current entry.
    pub fn new(navigation: NavigationControlProjection, source: NavigatorDataSourceHandle) -> Self {
        Self { navigation, source }
    }

    /// Borrows the supplied host testimony without querying or retaining a host.
    pub fn navigation(&self) -> &NavigationControlProjection {
        &self.navigation
    }
}

/// An explicit projected location and its dedicated application-bound intent sink.
///
/// Construction always requires hydration, including an equal-value initial binding.
/// Navigator retains these values and never a host, resolver or root registry.
pub struct NavigatorNavigation {
    pub(crate) projection: NavigatorLocationProjection,
    pub(crate) sink:       NavigatorNavigationSink,
    pub(crate) pending:    bool,
}

impl NavigatorNavigation {
    /// Creates a binding that will install its source once during Navigator Update.
    pub fn new(projection: NavigatorLocationProjection, sink: NavigatorNavigationSink) -> Self {
        Self {
            projection,
            sink,
            pending: true,
        }
    }
}
