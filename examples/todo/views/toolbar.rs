use super::super::model::{DateFilter, StatusFilter};
use halcyon::{
    core::{
        app::ScreenContext,
        composition::{flex, mount, widget},
        icon::IconId,
        layout::FlexParams,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::form_binder::{FormBinder, ValueSlot},
    prelude::{Button, Flex, TextField},
    widgets::{
        Toolbar, ToolbarGroup, ToolbarOverflow,
        dropdown_menu::DropdownMenu,
        flex_spacer::FlexSpacer,
        segmented_control::{Segment, SegmentedControl},
        tooltip_host::TooltipHost,
    },
};

pub(crate) struct ToolbarMenus {
    pub(crate) actions: DropdownMenu,
    pub(crate) sort:    DropdownMenu,
    pub(crate) theme:   DropdownMenu,
}

pub(crate) struct ToolbarView {
    #[cfg(test)]
    pub(crate) search:       WidgetHandle<TextField>,
    pub(crate) new_task:     WidgetHandle<Button>,
    pub(crate) actions:      WidgetHandle<DropdownMenu>,
    pub(crate) sort:         WidgetHandle<DropdownMenu>,
    pub(crate) theme:        WidgetHandle<DropdownMenu>,
    search_binder:           FormBinder,
    pub(crate) search_value: ValueSlot<String>,
}

impl ToolbarView {
    pub(crate) fn mount(
        tree: &mut WidgetTree,
        parent: NodeId,
        query: &str,
        menus: ToolbarMenus,
        on_status: impl Fn(StatusFilter) + 'static,
        on_date: impl Fn(DateFilter) + 'static,
    ) -> Self {
        // Toolbar owns its sealed ScrollArea/strip construction. Fill only its
        // returned ordinary content, and keep every control mounted on reflow.
        let toolbar = Toolbar::new().with_overflow(ToolbarOverflow::Wrap).with_group_spacing(4.0).mount(tree, parent);
        tree.set_flex(toolbar.toolbar, FlexParams::new(0.0, 0.0, 0.0));
        let content = toolbar.content;

        let search_binder = FormBinder::new();
        let search_value: ValueSlot<String> = search_binder.slot();
        let search_writer = search_value.writer();

        let mut search = TextField::new().with_placeholder("Search tasks").with_text(query);
        search.set_on_change(move |text| search_writer.set(text.to_owned()));

        let search_mount = mount(tree, content, widget(search).with_flex(FlexParams::fixed(180.0)).capture()).expect("TODO search field");

        mount(
            tree,
            content,
            widget(
                SegmentedControl::new(["All", "Open", "Completed"].into_iter().map(Segment::new).collect(), 0)
                    .with_equal_width(false)
                    .on_change(move |index| on_status(StatusFilter::ALL[index])),
            ),
        )
        .expect("TODO status filter");

        mount(
            tree,
            content,
            widget(
                SegmentedControl::new(["Any date", "Today", "Upcoming", "Overdue"].into_iter().map(Segment::new).collect(), 0)
                    .with_equal_width(false)
                    .on_change(move |index| on_date(DateFilter::ALL[index])),
            ),
        )
        .expect("TODO date filter");

        let ((), commands) = mount(
            tree,
            content,
            flex(Flex::row(), (widget(FlexSpacer::new()).with_flex(FlexParams::flexible(1.0)), widget(ToolbarGroup::new().with_spacing(4.0)).capture()))
                .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("TODO trailing command group");
        let commands = tree.resolve_widget(&commands).expect("new TODO command group");
        let new_task = mount(tree, commands, widget(Button::with_text("New task")).capture()).expect("TODO new task Button");

        let tip = mount(
            tree,
            commands,
            widget(TooltipHost::new("Actions for the focused task"))
                .with_flex(FlexParams::fixed(80.0))
                .capture(),
        )
        .expect("TODO action tooltip");
        let tip = tree.resolve_widget(&tip).expect("new TODO action tooltip");
        let actions = mount(tree, tip, widget(menus.actions).capture()).expect("TODO task menu");

        let sort = mount(tree, commands, widget(menus.sort).with_flex(FlexParams::fixed(64.0)).capture()).expect("TODO sort menu");

        let tip = mount(tree, commands, widget(TooltipHost::new("Theme")).capture()).expect("TODO theme tooltip");
        let tip = tree.resolve_widget(&tip).expect("new TODO theme tooltip");
        let theme = mount(tree, tip, widget(menus.theme.with_icon_trigger(IconId::SUN, IconId::MOON)).capture()).expect("TODO theme menu");

        #[cfg(not(test))]
        drop(search_mount);

        Self {
            #[cfg(test)]
            search: search_mount,
            new_task,
            actions,
            sort,
            theme,
            search_binder,
            search_value,
        }
    }

    pub(crate) fn take_query(&mut self, cx: &ScreenContext<'_>) -> Option<String> {
        let mut query = None;

        // NOTE: The search slot is allocated by search_binder and retained with it in this view.
        self.search_binder.bind(cx, |values| {
            query = values.take(&self.search_value).expect("mounted search slot");
        });

        query
    }
}
