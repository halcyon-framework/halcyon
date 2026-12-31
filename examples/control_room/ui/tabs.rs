//! Tab requests enter the ordinary command intake, independently of projection.

use super::*;
use halcyon::{
    model::tab_bar::{TabBarSink, tab_bar_sink},
    widgets::tab_bar::{TabBar, TabId},
};

pub(super) struct TabBinding {
    sink: TabBarSink,
    key:  FieldKey,
    ids:  Vec<TabId>,
}

impl Ui {
    pub fn take_tab_commands(&mut self) -> Vec<Command> {
        self.tab_bindings
            .iter()
            .filter_map(|binding| {
                let id = binding.sink.take()?;
                let ordinal = binding.ids.iter().position(|offered| *offered == id)?;

                Some(Command::Value(binding.key, Value::Choice(ordinal)))
            })
            .collect()
    }
}

impl Fields<'_> {
    pub fn tabs(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, options: &[&str], initial: usize, group: Group) -> usize {
        let key = FieldKey(name);
        let selected = {
            let mut model = self.shared.lock().expect("tab model");
            model.register(key, group, Value::Choice(initial), Rule::Choice(options.len()));
            model.fields[&key].value.choice()
        };
        let ids: Vec<_> = (0..options.len()).map(|index| TabId(index as u32 + 1)).collect();
        let entries: Vec<_> = ids.iter().zip(options).map(|(&id, &label)| (id, label, true)).collect();
        let sink = tab_bar_sink();
        let mut bar = TabBar::new(sink.clone());
        bar.set_tabs(&entries);
        bar.set_active_tab(ids.get(selected).copied());
        let handle = super::super::compose::put(tree, parent, bar, FlexParams::fixed(28.0));
        self.ui.tab_bindings.push(TabBinding { sink, key, ids: ids.clone() });

        // Only this projection writes the accepted tab. A sink is input, never
        // consumed by a revision-gated projection or by an unchanged echo.
        let mut projected = selected;
        self.ui.projections.push(Box::new(move |tree, model| {
            let next = model.fields[&key].value.choice();
            if next != projected {
                tree.update_widget(&handle, |bar, effects| {
                    bar.set_active_tab(ids.get(next).copied());
                    effects.invalidate_paint();
                })
                .expect("retained tab projection");
                projected = next;
            }
        }));

        selected
    }
}
