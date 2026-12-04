//! One deliberately nested TODO Screen, with a parent-owned header and frame.
//! Run with `cargo run --locked --example hosted_todo`.

#[allow(dead_code)]
#[path = "todo/main.rs"]
mod todo;

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams};
use halcyon::core::widget_tree::WidgetTree;
use halcyon::prelude::{Flex, Label};
use halcyon::runtime::actions::{
    ActionClaim, ActionDefinition, ActionId, ActionOutcome, ActionRequest, ActionSubject,
};
use halcyon::widgets::screen_host::ScreenHost;

fn main() {
    run();
}

/// Native and Web use this same App, theme and registered parent Screen.
pub fn run() {
    let mut config = AppConfig::new("Halcyon - Hosted TODO").with_size(1080.0, 720.0);
    config.theme = todo::todo_theme(false);
    App::new(config).run(HostedTodo::new());
}

/// A bounded one-child host, rather than a general Screen embedding adapter.
pub struct HostedTodo {
    todo: todo::TodoScreen,
}

impl HostedTodo {
    pub fn new() -> Self {
        Self {
            todo: todo::TodoScreen::new(),
        }
    }
}

impl Screen for HostedTodo {
    // The parent owns placement; the child owns everything within its frame.
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let root = cx.mount_child(Box::new(
            Flex::column().with_align_items(Alignment::Stretch),
        ));
        let header = cx.tree.add_child(
            root,
            Box::new(Flex::row().with_padding(EdgeInsets::all(10.0))),
            None,
            0,
        );
        cx.tree.set_flex(header, FlexParams::fixed(44.0));
        cx.tree.add_child(
            header,
            Box::new(Label::new("Workspace").with_size(20.0)),
            None,
            0,
        );
        // This ordinary allocation widget passes the final tight frame to TODO;
        // it adds no App registration and does not inspect the child's root.
        let content = cx
            .tree
            .add_child(root, Box::new(ScreenHost::new()), None, 0);
        cx.tree.set_flex(content, FlexParams::flexible(1.0));
        self.todo.mount(&mut ScreenFrameContext {
            app: &mut *cx.app,
            tree: &mut *cx.tree,
            parent_node: content,
        });
    }

    // Only this parent is registered. Forward the child's ordinary lifecycle once.
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.on_enter(cx);
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.on_leave(cx);
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        self.todo.handle_input(event, cx)
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.flush_pending_actions(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        self.todo.update(tree);
    }

    fn mark_rebuild(&mut self) {
        self.todo.mark_rebuild();
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.todo.take_rebuild_flag()
    }

    // AppRoot indexes the registered parent's definitions and operation owner.
    fn action_definitions(&self) -> &[ActionDefinition] {
        self.todo.action_definitions()
    }

    fn default_action_request(&self, id: ActionId) -> Option<ActionRequest> {
        self.todo.default_action_request(id)
    }

    fn evaluate_action(
        &self,
        request: &ActionRequest,
        subject: Option<&ActionSubject>,
    ) -> ActionClaim {
        self.todo.evaluate_action(request, subject)
    }

    fn execute_action(
        &mut self,
        cx: &mut ScreenContext<'_>,
        request: &ActionRequest,
        subject: &ActionSubject,
    ) -> ActionOutcome {
        self.todo.execute_action(cx, request, subject)
    }

    fn evaluate_action_confirmation(
        &self,
        request: &ActionRequest,
        subject: &ActionSubject,
    ) -> ActionClaim {
        self.todo.evaluate_action_confirmation(request, subject)
    }

    fn complete_action(
        &mut self,
        cx: &mut ScreenContext<'_>,
        request: &ActionRequest,
        subject: &ActionSubject,
    ) -> ActionOutcome {
        self.todo.complete_action(cx, request, subject)
    }
}

#[cfg(test)]
#[path = "hosted_todo/tests.rs"]
mod tests;
