#[macro_export]
macro_rules! replace_widget {
    ($tree:expr, $id:expr, $widget:expr) => {{
        use halcyon::core::math::RectF;

        let (temp, _, _) = $tree
            .take_widget($id)
            .expect("replace_widget: invalid NodeId");

        drop(temp);

        $tree.restore_widget($id, Box::new($widget), RectF::zero());
    }};
}
