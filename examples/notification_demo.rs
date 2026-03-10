// Notification Demo: exercises RFC-HAL-269 (toast stack) and RFC-HAL-270 (notification log).

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::Justification;
use halcyon::model::form_binder::FormBinder;
use halcyon::model::notification::{NotificationId, NotificationLevel};
use halcyon::model::toast::ToastAction;
use halcyon::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("Notification Demo").with_size(800.0, 520.0));
    app.run(NotificationDemoScreen::new());
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

struct NotificationDemoScreen {
    binder: FormBinder,
    needs_rebuild: bool,
    placeholder: Label,
    undo_counter: u32,
    notification_counter: u32,
    spam_counter: u32,
    dismiss_ids: Vec<u64>,
}

impl NotificationDemoScreen {
    fn new() -> Self {
        Self {
            binder: FormBinder::new(),
            needs_rebuild: true,
            placeholder: Label::new(""),
            undo_counter: 0,
            notification_counter: 0,
            spam_counter: 0,
            dismiss_ids: Vec::new(),
        }
    }
}

impl Screen for NotificationDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let writer = self.binder.writer();

        // Snapshot notification log and collect dismiss ids.
        let mgr = cx.app.notification_manager.borrow();
        let entries: Vec<_> = mgr.iter().cloned().collect();
        drop(mgr);
        self.dismiss_ids = entries.iter().map(|e| e.id.0).collect();

        let root = cx.mount_child(Box::new(
            Flex::column()
                .with_spacing(12.0)
                .with_padding(EdgeInsets::all(24.0)),
        ));

        // Title
        let mut slot: i16 = 0;
        cx.tree.add_child(
            root,
            Box::new(Label::new("Notification Demo").with_size(18.0)),
            None,
            slot,
        );
        slot += 1;

        // Main row: left controls + right log
        let main_row = cx.tree.add_child(
            root,
            Box::new(
                Flex::row()
                    .with_spacing(16.0)
                    .with_justify_content(Justification::Start),
            ),
            None,
            slot,
        );

        // =====================================================================
        // Left column: controls
        // =====================================================================
        let left_col = cx.tree.add_child(
            main_row,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );

        let mut left_slot: i16 = 0;

        // Toast button row
        let toast_row = cx.tree.add_child(
            left_col,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_justify_content(Justification::Start),
            ),
            None,
            left_slot,
        );
        left_slot += 1;

        // [Show Toast]
        let btn = cx
            .tree
            .add_child(toast_row, Box::new(Label::new("")), None, 0);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Show Toast")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("show_toast", writer.clone())),
        );

        // [Show Action Toast]
        let btn = cx
            .tree
            .add_child(toast_row, Box::new(Label::new("")), None, 1);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Show Action Toast")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("show_action_toast", writer.clone())),
        );

        // [Spam (×5)]
        let btn = cx
            .tree
            .add_child(toast_row, Box::new(Label::new("")), None, 2);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Spam (×5)")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("spam", writer.clone())),
        );

        // Spacer
        cx.tree.add_child(
            left_col,
            Box::new(FixedSpacer::vertical(8.0)),
            None,
            left_slot,
        );
        left_slot += 1;

        // Notification button row
        let notif_row = cx.tree.add_child(
            left_col,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_justify_content(Justification::Start),
            ),
            None,
            left_slot,
        );
        left_slot += 1;

        // [Log Info]
        let btn = cx
            .tree
            .add_child(notif_row, Box::new(Label::new("")), None, 0);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Log Info")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("log_info", writer.clone())),
        );

        // [Log Warning]
        let btn = cx
            .tree
            .add_child(notif_row, Box::new(Label::new("")), None, 1);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Log Warning")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("log_warning", writer.clone())),
        );

        // [Log Error]
        let btn = cx
            .tree
            .add_child(notif_row, Box::new(Label::new("")), None, 2);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Log Error")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("log_error", writer.clone())),
        );

        // [Log + Toast]
        let btn = cx
            .tree
            .add_child(left_col, Box::new(Label::new("")), None, left_slot);
        let lbl = cx
            .tree
            .add_child(btn, Box::new(Label::new("Log + Toast")), None, 0);
        cx.tree.replace_widget_only(
            btn,
            Box::new(Button::new(lbl).with_binding("log_and_toast", writer.clone())),
        );
        left_slot += 1;

        // Spacer
        cx.tree.add_child(
            left_col,
            Box::new(FixedSpacer::vertical(16.0)),
            None,
            left_slot,
        );
        left_slot += 1;

        // Undo counter label
        let counter_text = format!("Undo count: {}", self.undo_counter);
        cx.tree.add_child(
            left_col,
            Box::new(Label::new(&counter_text)),
            None,
            left_slot,
        );

        // =====================================================================
        // Right column: notification log
        // =====================================================================
        let right_col = cx.tree.add_child(
            main_row,
            Box::new(Flex::column().with_spacing(6.0)),
            None,
            1,
        );

        let mut right_slot: i16 = 0;

        // Header
        cx.tree.add_child(
            right_col,
            Box::new(Label::new("Notifications").with_size(13.0)),
            None,
            right_slot,
        );
        right_slot += 1;

        if entries.is_empty() {
            cx.tree.add_child(
                right_col,
                Box::new(Label::new("No notifications")),
                None,
                right_slot,
            );
        } else {
            for entry in entries.iter() {
                let entry_row = cx.tree.add_child(
                    right_col,
                    Box::new(
                        Flex::row()
                            .with_spacing(8.0)
                            .with_padding(EdgeInsets::symmetric(8.0, 6.0)),
                    ),
                    None,
                    right_slot,
                );
                right_slot += 1;

                // Level indicator
                let indicator = match entry.level {
                    NotificationLevel::Error => "●",
                    NotificationLevel::Warning => "△",
                    NotificationLevel::Info => "○",
                };
                cx.tree
                    .add_child(entry_row, Box::new(Label::new(indicator)), None, 0);

                // Message
                cx.tree
                    .add_child(entry_row, Box::new(Label::new(&entry.message)), None, 1);

                // Spacer (push dismiss button to right)
                cx.tree
                    .add_child(entry_row, Box::new(FlexSpacer::new()), None, 2);

                // [×] dismiss button
                let binding_name = format!("dismiss_{}", entry.id.0);
                let btn = cx
                    .tree
                    .add_child(entry_row, Box::new(Label::new("")), None, 3);
                let lbl = cx.tree.add_child(btn, Box::new(Label::new("×")), None, 0);
                cx.tree.replace_widget_only(
                    btn,
                    Box::new(Button::new(lbl).with_binding(&binding_name, writer.clone())),
                );
            }

            // [Clear All] button
            let btn = cx
                .tree
                .add_child(right_col, Box::new(Label::new("")), None, right_slot);
            let lbl = cx
                .tree
                .add_child(btn, Box::new(Label::new("Clear All")), None, 0);
            cx.tree.replace_widget_only(
                btn,
                Box::new(Button::new(lbl).with_binding("clear_all_notifications", writer.clone())),
            );
        }

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut show_toast = false;
        let mut show_action_toast = false;
        let mut spam = false;
        let mut log_info = false;
        let mut log_warning = false;
        let mut log_error = false;
        let mut log_and_toast = false;
        let mut clear_all = false;
        let mut dismiss_list: Vec<u64> = Vec::new();

        let dismiss_ids = self.dismiss_ids.clone();

        self.binder.bind(cx, |b| {
            if b.bool("show_toast").take().is_some() {
                show_toast = true;
            }
            if b.bool("show_action_toast").take().is_some() {
                show_action_toast = true;
            }
            if b.bool("spam").take().is_some() {
                spam = true;
            }
            if b.bool("log_info").take().is_some() {
                log_info = true;
            }
            if b.bool("log_warning").take().is_some() {
                log_warning = true;
            }
            if b.bool("log_error").take().is_some() {
                log_error = true;
            }
            if b.bool("log_and_toast").take().is_some() {
                log_and_toast = true;
            }
            if b.bool("clear_all_notifications").take().is_some() {
                clear_all = true;
            }
            for &id in &dismiss_ids {
                let key = format!("dismiss_{}", id);
                if b.bool(&key).take().is_some() {
                    dismiss_list.push(id);
                }
            }
        });

        if show_toast {
            cx.push_toast("File saved successfully.", 4000, None);
            self.needs_rebuild = true;
        }

        if show_action_toast {
            cx.push_toast(
                "Item deleted.",
                6000,
                Some(ToastAction {
                    label: "Undo".to_string(),
                }),
            );
            self.undo_counter += 1;
            self.needs_rebuild = true;
        }

        if spam {
            self.spam_counter += 1;
            for i in 0..5 {
                cx.push_toast(
                    format!("Spam #{} toast {}/5", self.spam_counter, i + 1),
                    4000,
                    None,
                );
            }
            self.needs_rebuild = true;
        }

        if log_info {
            cx.push_notification(
                NotificationLevel::Info,
                format!("Info event #{}", self.notification_counter),
                None::<String>,
                None,
                now_ms(),
            );
            self.notification_counter += 1;
            self.needs_rebuild = true;
        }

        if log_warning {
            cx.push_notification(
                NotificationLevel::Warning,
                format!("Warning event #{}", self.notification_counter),
                None::<String>,
                None,
                now_ms(),
            );
            self.notification_counter += 1;
            self.needs_rebuild = true;
        }

        if log_error {
            cx.push_notification(
                NotificationLevel::Error,
                format!("Error event #{}", self.notification_counter),
                None::<String>,
                None,
                now_ms(),
            );
            self.notification_counter += 1;
            self.needs_rebuild = true;
        }

        if log_and_toast {
            cx.push_notification(
                NotificationLevel::Info,
                "Synced successfully.",
                None::<String>,
                None,
                now_ms(),
            );
            cx.push_toast("Synced.", 3000, None);
            self.needs_rebuild = true;
        }

        if clear_all {
            cx.app.notification_manager.borrow_mut().clear();
            self.needs_rebuild = true;
        }

        for id in dismiss_list {
            cx.app
                .notification_manager
                .borrow_mut()
                .remove(NotificationId(id));
            self.needs_rebuild = true;
        }
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
