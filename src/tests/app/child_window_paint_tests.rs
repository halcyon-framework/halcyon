use super::*;
use crate::{core::paint::Color, platform::font_manager_text_engine::FontManagerTextEngine};

const SCALE: f32 = 2.0;
const CLIP: RectF = RectF {
    x:      2.0,
    y:      3.0,
    width:  200.0,
    height: 120.0,
};

struct ChildPainter {
    name:             &'static str,
    accepts:          bool,
    tag:              u64,
    emits:            bool,
    clips:            bool,
    leaves_clip_open: bool,
    calls:            Rc<RefCell<Vec<&'static str>>>,
}

impl ChildPainter {
    fn new(name: &'static str, accepts: bool, tag: u64, calls: &Rc<RefCell<Vec<&'static str>>>) -> Self {
        Self {
            name,
            accepts,
            tag,
            emits: true,
            clips: false,
            leaves_clip_open: false,
            calls: calls.clone(),
        }
    }
}

impl Screen for ChildPainter {
    fn paint_child_window_scene(&self, window: &ChildWindowSceneState, cx: &mut ChildWindowPaintContext<'_>) -> bool {
        self.calls.borrow_mut().push(self.name);
        assert_eq!(window.window_id, WindowId(42));
        assert_eq!(window.bounds, RectF::new(0.0, 0.0, 640.0, 480.0));
        assert_eq!(cx.scene.scale_factor(), SCALE);
        if self.emits {
            if self.clips {
                cx.scene.begin_clip(CLIP, None);
            }
            cx.scene
                .push_rect(rect(self.tag), Color::from_linear(0.25, 0.5, 0.75, 1.0), 7, Some(SceneNodeKey::new(self.tag)));
            if self.clips && !self.leaves_clip_open {
                cx.scene.end_clip();
            }
            cx.scene.push_rect(rect(self.tag + 1), Color::BLACK, 9, Some(SceneNodeKey::new(self.tag + 1)));
            cx.action_regions.extend([
                ChildWindowActionRegion {
                    action: ChildWindowAction::Confirm,
                    rect:   rect(self.tag),
                },
                ChildWindowActionRegion {
                    action: ChildWindowAction::Cancel,
                    rect:   rect(self.tag + 1),
                },
            ]);
        }
        self.accepts
    }
}

fn rect(tag: u64) -> RectF {
    RectF::new(tag as f32, 12.0, 48.0, 20.0)
}

fn child() -> ChildWindowSceneState {
    ChildWindowSceneState {
        window_id:        WindowId(42),
        parent_window_id: WindowId::PRIMARY,
        title:            "Child scene".into(),
        bounds:           RectF::new(0.0, 0.0, 640.0, 480.0),
        edit_buffer:      "retained child text".into(),
        hovered_action:   None,
        armed_action:     None,
    }
}

fn app_root(theme: &Theme) -> AppRoot {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    AppRoot::new(AppContext::new(theme.clone()), root)
}

fn assert_output(builder: SceneBuilder, actions: Vec<ChildWindowActionRegion>, theme: &Theme, tag: u64, clipped: bool) {
    assert_eq!(builder.scale_factor(), SCALE);
    assert_eq!(builder.clip_stack_depth(), 0, "declined clip state must not enter the accepted builder");
    let scene = builder.build();
    let clear: crate::core::scene::Color = theme.colors.surfaces.base0.into();
    assert_eq!(scene.clear_color, clear);
    assert_eq!(scene.root.len(), 2, "declined callback scene output must be discarded");
    let first = if clipped {
        let SceneNode::Clip(clip) = &scene.root[0] else {
            panic!("accepted clip missing")
        };
        assert_eq!(clip.rect, CLIP);
        assert_eq!(clip.children.len(), 1);
        &clip.children[0]
    } else {
        &scene.root[0]
    };
    for (node, key, z, color) in [
        (first, tag, 7, Color::from_linear(0.25, 0.5, 0.75, 1.0)),
        (&scene.root[1], tag + 1, 9, Color::BLACK),
    ] {
        let SceneNode::Rect(node) = node else { panic!("accepted rectangle missing") };
        assert_eq!(node.rect, rect(key));
        assert_eq!(node.key, Some(SceneNodeKey::new(key)));
        assert_eq!(node.z_index, z);
        let expected: crate::core::scene::Color = color.into();
        assert_eq!(node.color, expected);
    }
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].action, ChildWindowAction::Confirm);
    assert_eq!(actions[0].rect, rect(tag));
    assert_eq!(actions[1].action, ChildWindowAction::Cancel);
    assert_eq!(actions[1].rect, rect(tag + 1));
}

#[test]
fn child_window_paint_declining_modal_cannot_contaminate_accepting_base() {
    for leaves_clip_open in [false, true] {
        let theme = Theme::dark();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut app = app_root(&theme);
        app.screens.push(Box::new(ChildPainter::new("base", true, 10, &calls)));
        let mut modal = ChildPainter::new("modal", false, 20, &calls);
        modal.clips = true;
        modal.leaves_clip_open = leaves_clip_open;
        app.modals.open(Box::new(modal));
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let (builder, actions) = app
            .paint_child_window_scene_modal_first(&child(), &theme, &mut text, SCALE)
            .expect("base accepts");
        assert_eq!(*calls.borrow(), ["modal", "base"]);
        assert_eq!((app.modals.len(), app.screens.len()), (1, 1));
        assert_output(builder, actions, &theme, 10, false);
    }
}

#[test]
fn child_window_paint_accepting_modal_short_circuits_base() {
    let theme = Theme::light();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut app = app_root(&theme);
    app.screens.push(Box::new(ChildPainter::new("base", true, 10, &calls)));
    let mut modal = ChildPainter::new("modal", true, 20, &calls);
    modal.clips = true;
    app.modals.open(Box::new(modal));
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let (builder, actions) = app
        .paint_child_window_scene_modal_first(&child(), &theme, &mut text, SCALE)
        .expect("modal accepts");
    assert_eq!(*calls.borrow(), ["modal"]);
    assert_eq!((app.modals.len(), app.screens.len()), (1, 1));
    assert_output(builder, actions, &theme, 20, true);
}

#[test]
fn child_window_paint_all_declined_has_no_output_or_lower_stack_fallback() {
    let theme = Theme::dark();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut app = app_root(&theme);
    app.screens.push(Box::new(ChildPainter::new("lower base", true, 100, &calls)));
    app.modals.open(Box::new(ChildPainter::new("lower modal", true, 200, &calls)));
    let mut base = ChildPainter::new("base", false, 10, &calls);
    base.clips = true;
    base.leaves_clip_open = true;
    app.screens.push(Box::new(base));
    let mut modal = ChildPainter::new("modal", false, 20, &calls);
    modal.clips = true;
    modal.leaves_clip_open = true;
    app.modals.open(Box::new(modal));
    let mut text = FontManagerTextEngine::new_with_system_ui();
    assert!(app.paint_child_window_scene_modal_first(&child(), &theme, &mut text, SCALE).is_none());
    assert_eq!(*calls.borrow(), ["modal", "base"]);
    assert_eq!((app.modals.len(), app.screens.len()), (2, 2));

    let mut empty = app_root(&theme);
    assert!(empty.paint_child_window_scene_modal_first(&child(), &theme, &mut text, SCALE).is_none());
}

#[test]
fn child_window_paint_empty_true_remains_accepted() {
    let theme = Theme::light();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let mut app = app_root(&theme);
    app.screens.push(Box::new(ChildPainter::new("base", true, 10, &calls)));
    let mut modal = ChildPainter::new("modal", true, 20, &calls);
    modal.emits = false;
    app.modals.open(Box::new(modal));
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let (builder, actions) = app
        .paint_child_window_scene_modal_first(&child(), &theme, &mut text, SCALE)
        .expect("empty modal is handled");
    assert_eq!(*calls.borrow(), ["modal"]);
    assert_eq!((app.modals.len(), app.screens.len()), (1, 1));
    assert_eq!(builder.scale_factor(), SCALE);
    assert_eq!(builder.clip_stack_depth(), 0);
    let scene = builder.build();
    let clear: crate::core::scene::Color = theme.colors.surfaces.base0.into();
    assert_eq!(scene.clear_color, clear);
    assert!(scene.root.is_empty());
    assert!(actions.is_empty());
}
