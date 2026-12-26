/// Box a widget and replace the widget at the supplied node.
///
/// Calls [`WidgetTree::replace_widget_only`](crate::core::widget_tree::WidgetTree::replace_widget_only)
/// on the supplied tree with the node ID and the boxed widget.
#[macro_export]
macro_rules! replace_widget {
    ($tree:expr, $id:expr, $widget:expr) => {{ $tree.replace_widget_only($id, Box::new($widget)); }};
}
