    use super::{
        AppConfig, AppContext, AppRoot, RectF, Screen, ScreenEntry, ScreenFrameContext, Theme,
        WidgetTree, startup_viewport_rect,
    };
    use crate::core::widget::Widget;
    use crate::widgets::label::Label;
    use winit::dpi::PhysicalSize;

    struct ReadinessScreen(Result<bool, String>, Label);

    impl Screen for ReadinessScreen {
        fn build<'a>(&'a mut self, _: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            &mut self.1
        }

        fn startup_ready(&self) -> Result<bool, String> {
            self.0.clone()
        }

        fn flush_pending_actions(&mut self, _: &mut super::ScreenContext<'_>) {
            if self.0 == Ok(false) {
                self.0 = Ok(true);
            }
        }
    }

    fn readiness_screen(readiness: Result<bool, String>) -> Box<dyn Screen> {
        Box::new(ReadinessScreen(readiness, Label::new("startup")))
    }

    #[test]
    fn startup_readiness_combines_active_screen_and_modals_without_masking_failure() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(Label::new("host")), None, 0);
        let mut root = AppRoot::new(AppContext::new(Theme::default()), host);
        assert_eq!(root.startup_ready(), Ok(true));
        root.screens
            .push(readiness_screen(Err("inactive screen".into())));
        root.screens.push(readiness_screen(Ok(true)));
        assert_eq!(root.startup_ready(), Ok(true));
        root.modals
            .stack
            .push(ScreenEntry::new(readiness_screen(Ok(false))));
        assert_eq!(root.startup_ready(), Ok(false));
        root.screens.push(readiness_screen(Ok(false)));
        root.modals
            .stack
            .push(ScreenEntry::new(readiness_screen(Err(
                "modal resource failure".into(),
            ))));
        assert_eq!(root.startup_ready(), Err("modal resource failure".into()));
        root.modals.stack.clear();
        root.screens
            .push(readiness_screen(Err("screen resource failure".into())));
        assert_eq!(root.startup_ready(), Err("screen resource failure".into()));
    }

    #[test]
    fn startup_lower_modal_receives_action_settlement_before_readiness() {
        let mut tree = WidgetTree::new();
        let host = tree.create_root(Box::new(Label::new("host")), None, 0);
        let mut root = AppRoot::new(AppContext::new(Theme::default()), host);
        root.screens.push(readiness_screen(Ok(true)));
        for _ in 0..2 {
            root.modals
                .stack
                .push(ScreenEntry::new(readiness_screen(Ok(false))));
        }
        root.flush_pending_actions_all(&mut tree);
        assert_eq!(root.startup_ready(), Ok(false));
        root.flush_pending_startup_modal_actions(&mut tree);
        assert_eq!(root.startup_ready(), Ok(true));
        assert_eq!(root.modals.stack.len(), 2);
    }

    #[test]
    fn startup_fullscreen_config_defaults_and_builder_preserve_windowed_size() {
        let default = AppConfig::default();
        assert!(!default.fullscreen);
        assert_eq!(default.title, "Halcyon App");
        assert_eq!((default.width, default.height), (800.0, 600.0));

        let windowed = AppConfig::new("Home").with_size(720.0, 480.0);
        assert!(!windowed.fullscreen);
        let fullscreen = windowed.with_fullscreen(true);
        assert!(fullscreen.fullscreen);
        assert_eq!(fullscreen.title, "Home");
        assert_eq!((fullscreen.width, fullscreen.height), (720.0, 480.0));

        let resized = fullscreen.with_size(960.0, 640.0);
        assert!(resized.fullscreen);
        let restored = resized.with_fullscreen(false);
        assert!(!restored.fullscreen);
        assert_eq!(restored.title, "Home");
        assert_eq!((restored.width, restored.height), (960.0, 640.0));
    }

    #[test]
    fn startup_fullscreen_initial_bounds_use_obtained_extent_once() {
        let config = AppConfig::new("Home")
            .with_size(720.0, 480.0)
            .with_fullscreen(true);
        for (scale, expected) in [
            (1.0, RectF::new(0.0, 0.0, 1920.0, 1080.0)),
            (1.25, RectF::new(0.0, 0.0, 1536.0, 864.0)),
            (2.0, RectF::new(0.0, 0.0, 960.0, 540.0)),
        ] {
            let actual = startup_viewport_rect(PhysicalSize::new(1920, 1080), scale);
            assert_eq!(actual, expected);
            assert_ne!(actual, RectF::new(0.0, 0.0, config.width, config.height));
        }
        for scale in [1.0, 1.25, 2.0] {
            let physical = PhysicalSize::new(
                (config.width * scale) as u32,
                (config.height * scale) as u32,
            );
            assert_eq!(
                startup_viewport_rect(physical, scale),
                RectF::new(0.0, 0.0, config.width, config.height),
            );
        }
    }
