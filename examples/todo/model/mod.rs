use chrono::NaiveDate;
use std::cmp::Ordering;
use std::collections::BTreeMap;

mod fixtures;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TaskId(pub(crate) u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectGroup {
    Personal,
    Work,
    Learning,
}

impl ProjectGroup {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Personal => "Personal",
            Self::Work => "Work",
            Self::Learning => "Learning",
        }
    }

    pub(crate) const fn tag(self) -> TagId {
        match self {
            Self::Personal => TagId::Personal,
            Self::Work => TagId::Work,
            Self::Learning => TagId::Learning,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectId {
    Home,
    Shopping,
    Portfolio,
    Website,
    Rust,
    Graphics,
}

impl ProjectId {
    pub(crate) const ALL: [Self; 6] = [
        Self::Home,
        Self::Shopping,
        Self::Portfolio,
        Self::Website,
        Self::Rust,
        Self::Graphics,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Shopping => "Shopping",
            Self::Portfolio => "Portfolio",
            Self::Website => "Website",
            Self::Rust => "Rust",
            Self::Graphics => "Graphics",
        }
    }

    pub(crate) const fn group(self) -> ProjectGroup {
        match self {
            Self::Home | Self::Shopping => ProjectGroup::Personal,
            Self::Portfolio | Self::Website => ProjectGroup::Work,
            Self::Rust | Self::Graphics => ProjectGroup::Learning,
        }
    }

    pub(crate) const fn color(self) -> [u8; 3] {
        match self.group() {
            ProjectGroup::Personal => [110, 145, 120],
            ProjectGroup::Work => [100, 135, 170],
            ProjectGroup::Learning => [145, 125, 170],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ProjectScope {
    #[default]
    All,
    Group(ProjectGroup),
    Leaf(ProjectId),
}

impl ProjectScope {
    pub(crate) fn contains(self, project: ProjectId) -> bool {
        match self {
            Self::All => true,
            Self::Group(group) => project.group() == group,
            Self::Leaf(leaf) => project == leaf,
        }
    }

    pub(crate) fn default_project(self) -> ProjectId {
        ProjectId::ALL
            .into_iter()
            .find(|project| self.contains(*project))
            .unwrap_or(ProjectId::Home)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Priority {
    Low,
    Normal,
    High,
}

impl Priority {
    pub(crate) const ALL: [Self; 3] = [Self::Low, Self::Normal, Self::High];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagId {
    Personal = 1,
    Work,
    Learning,
    Design,
    Errand,
    Finance,
}

impl TagId {
    pub(crate) const ALL: [Self; 6] = [
        Self::Personal,
        Self::Work,
        Self::Learning,
        Self::Design,
        Self::Errand,
        Self::Finance,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Personal => "Personal",
            Self::Work => "Work",
            Self::Learning => "Learning",
            Self::Design => "Design",
            Self::Errand => "Errand",
            Self::Finance => "Finance",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Task {
    pub(crate) id: TaskId,
    pub(crate) title: String,
    pub(crate) project: ProjectId,
    pub(crate) priority: Priority,
    pub(crate) completed: bool,
    pub(crate) due: NaiveDate,
    pub(crate) estimate: u16,
    pub(crate) color: [u8; 3],
    pub(crate) tags: Vec<TagId>,
    pub(crate) notes: String,
}

#[derive(Debug)]
pub(crate) enum Edit {
    Title(String),
    Project(ProjectId),
    Priority(Priority),
    Completed(bool),
    Due(NaiveDate),
    Estimate(u16),
    Color([u8; 3]),
    Tags(Vec<TagId>),
    Notes(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StatusFilter {
    #[default]
    All,
    Open,
    Completed,
}

impl StatusFilter {
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Open, Self::Completed];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DateFilter {
    #[default]
    Any,
    Today,
    Upcoming,
    Overdue,
}

impl DateFilter {
    pub(crate) const ALL: [Self; 4] = [Self::Any, Self::Today, Self::Upcoming, Self::Overdue];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Filters {
    pub(crate) project: ProjectScope,
    pub(crate) status: StatusFilter,
    pub(crate) date: DateFilter,
    pub(crate) query: String,
}

impl Filters {
    fn matches(&self, task: &Task, today: NaiveDate) -> bool {
        self.project.contains(task.project)
            && match self.status {
                StatusFilter::All => true,
                StatusFilter::Open => !task.completed,
                StatusFilter::Completed => task.completed,
            }
            && match self.date {
                DateFilter::Any => true,
                DateFilter::Today => task.due == today,
                DateFilter::Upcoming => {
                    (1..=7).contains(&task.due.signed_duration_since(today).num_days())
                }
                DateFilter::Overdue => task.due < today && !task.completed,
            }
            && (self.query.is_empty()
                || task
                    .title
                    .to_lowercase()
                    .contains(&self.query.to_lowercase()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortField {
    Title,
    Priority,
    Due,
    Completed,
}

impl SortField {
    pub(crate) const ALL: [Self; 4] = [Self::Title, Self::Priority, Self::Due, Self::Completed];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Title => "Task",
            Self::Priority => "Priority",
            Self::Due => "Due date",
            Self::Completed => "Completed",
        }
    }

    fn compare(self, a: &Task, b: &Task) -> Ordering {
        match self {
            Self::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            Self::Priority => a.priority.cmp(&b.priority),
            Self::Due => a.due.cmp(&b.due),
            Self::Completed => a.completed.cmp(&b.completed),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) total: usize,
    pub(crate) today: usize,
    pub(crate) overdue: usize,
    pub(crate) completed: usize,
}

impl Counts {
    pub(crate) fn progress(self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.completed as f32 / self.total as f32
        }
    }
}

pub(crate) struct Planner {
    tasks: BTreeMap<TaskId, Task>,
    drafts: BTreeMap<TaskId, Task>,
    next_id: u64,
    filters: Filters,
    today: NaiveDate,
    current: Option<TaskId>,
    order_input_revision: u64,
    editor_revision: u64,
}

impl Planner {
    pub(crate) fn new(today: NaiveDate) -> Self {
        let tasks: BTreeMap<_, _> = fixtures::tasks(today).map(|task| (task.id, task)).collect();
        let next_id = tasks
            .keys()
            .next_back()
            .map_or(0, |id| id.0)
            .checked_add(1)
            .expect("task identity exhausted");
        Self {
            tasks,
            drafts: BTreeMap::new(),
            next_id,
            filters: Filters::default(),
            today,
            current: None,
            order_input_revision: 1,
            editor_revision: 1,
        }
    }

    pub(crate) fn task(&self, id: TaskId) -> Option<&Task> {
        self.tasks.get(&id)
    }

    pub(crate) fn draft(&self, id: TaskId) -> Option<&Task> {
        self.drafts.get(&id).or_else(|| self.task(id))
    }

    pub(crate) fn has_draft(&self, id: TaskId) -> bool {
        self.drafts.contains_key(&id)
    }

    pub(crate) fn current(&self) -> Option<TaskId> {
        self.current
    }

    pub(crate) fn clear_current(&mut self) -> bool {
        if self.current.take().is_none() {
            return false;
        }
        self.bump_editor();
        true
    }

    pub(crate) fn editor_revision(&self) -> u64 {
        self.editor_revision
    }

    pub(crate) fn order_input_revision(&self) -> u64 {
        self.order_input_revision
    }

    pub(crate) fn today(&self) -> NaiveDate {
        self.today
    }

    pub(crate) fn filters(&self) -> &Filters {
        &self.filters
    }

    pub(crate) fn set_today(&mut self, today: NaiveDate) {
        if self.today != today {
            self.today = today;
            self.reproject();
        }
    }

    pub(crate) fn filter(&mut self, update: impl FnOnce(&mut Filters)) {
        let before = self.filters.clone();
        update(&mut self.filters);
        if before != self.filters {
            self.reproject();
        }
    }

    pub(crate) fn contains_visible(&self, id: TaskId) -> bool {
        self.task(id)
            .is_some_and(|task| self.filters.matches(task, self.today))
    }

    pub(crate) fn select(&mut self, id: TaskId) {
        if self.contains_visible(id) && self.current != Some(id) {
            self.current = Some(id);
            self.bump_editor();
        }
    }

    pub(crate) fn counts(&self) -> Counts {
        self.tasks
            .values()
            .fold(Counts::default(), |mut counts, task| {
                counts.total += 1;
                counts.today += usize::from(task.due == self.today);
                counts.overdue += usize::from(task.due < self.today && !task.completed);
                counts.completed += usize::from(task.completed);
                counts
            })
    }

    pub(crate) fn matching_count(&self) -> usize {
        self.tasks
            .values()
            .filter(|task| self.filters.matches(task, self.today))
            .count()
    }

    pub(crate) fn ordered_ids(&self, terms: &[(SortField, bool)]) -> Vec<TaskId> {
        let mut tasks: Vec<_> = self
            .tasks
            .values()
            .filter(|task| self.filters.matches(task, self.today))
            .collect();
        tasks.sort_by(|a, b| {
            for (field, descending) in terms {
                let cmp = field.compare(a, b);
                if cmp != Ordering::Equal {
                    return if *descending { cmp.reverse() } else { cmp };
                }
            }
            (a.due, a.id).cmp(&(b.due, b.id))
        });
        tasks.into_iter().map(|task| task.id).collect()
    }

    pub(crate) fn edit(&mut self, id: TaskId, edit: Edit) -> bool {
        let Some(committed) = self.tasks.get(&id) else {
            return false;
        };
        let before = self.drafts.get(&id).unwrap_or(committed);
        if before.completed && !matches!(edit, Edit::Completed(_)) {
            return false;
        }
        let mut after = before.clone();
        match edit {
            Edit::Title(value) => after.title = value,
            Edit::Project(value) => after.project = value,
            Edit::Priority(value) => after.priority = value,
            Edit::Completed(value) => after.completed = value,
            Edit::Due(value) => after.due = value,
            Edit::Estimate(value) if value <= 1440 => after.estimate = value,
            Edit::Estimate(_) => return false,
            Edit::Color(value) => after.color = value,
            Edit::Tags(value) => after.tags = value,
            Edit::Notes(value) => after.notes = value,
        }
        if after != *before {
            if after == *committed {
                self.drafts.remove(&id);
            } else {
                self.drafts.insert(id, after);
            }
            self.bump_editor();
        }
        true
    }

    pub(crate) fn apply(&mut self, id: TaskId) -> Result<bool, &'static str> {
        let Some(draft) = self.drafts.get(&id) else {
            return Ok(false);
        };
        Self::validate_title(&draft.title)?;
        let task = self.drafts.remove(&id).expect("validated draft");
        self.tasks.insert(id, task);
        self.reproject();
        self.bump_editor();
        Ok(true)
    }

    pub(crate) fn cancel(&mut self, id: TaskId) -> bool {
        let changed = self.drafts.remove(&id).is_some();
        if changed {
            self.bump_editor();
        }
        changed
    }

    pub(crate) fn complete(&mut self, id: TaskId, value: bool) -> bool {
        let Some(task) = self.tasks.get_mut(&id) else {
            return false;
        };
        let committed_changed = task.completed != value;
        task.completed = value;
        let mut draft_changed = false;
        if let Some(draft) = self.drafts.get_mut(&id) {
            draft_changed = draft.completed != value;
            draft.completed = value;
            if *draft == *task {
                self.drafts.remove(&id);
            }
        }
        if committed_changed {
            self.reproject();
        }
        if committed_changed || draft_changed {
            self.bump_editor();
        }
        true
    }

    pub(crate) fn set_priority(&mut self, id: TaskId, value: Priority) -> bool {
        let Some(task) = self.tasks.get_mut(&id) else {
            return false;
        };
        if task.completed {
            return false;
        }
        let committed_changed = task.priority != value;
        task.priority = value;
        let mut draft_changed = false;
        if let Some(draft) = self.drafts.get_mut(&id) {
            draft_changed = draft.priority != value;
            draft.priority = value;
            if *draft == *task {
                self.drafts.remove(&id);
            }
        }
        if committed_changed {
            self.reproject();
        }
        if committed_changed || draft_changed {
            self.bump_editor();
        }
        true
    }

    pub(crate) fn set_due(&mut self, id: TaskId, value: NaiveDate) -> bool {
        let Some(task) = self.tasks.get_mut(&id) else {
            return false;
        };
        let committed_changed = task.due != value;
        task.due = value;
        let mut draft_changed = false;
        if let Some(draft) = self.drafts.get_mut(&id) {
            draft_changed = draft.due != value;
            draft.due = value;
            if *draft == *task {
                self.drafts.remove(&id);
            }
        }
        if committed_changed {
            self.reproject();
        }
        if committed_changed || draft_changed {
            self.bump_editor();
        }
        true
    }

    pub(crate) fn create(
        &mut self,
        title: String,
        project: ProjectId,
    ) -> Result<TaskId, &'static str> {
        Self::validate_title(&title)?;
        let id = self.allocate();
        self.tasks.insert(
            id,
            Task {
                id,
                title,
                project,
                priority: Priority::Normal,
                completed: false,
                due: self.today,
                estimate: 60,
                color: project.color(),
                tags: Vec::new(),
                notes: String::new(),
            },
        );
        self.reproject();
        self.select(id);
        Ok(id)
    }

    pub(crate) fn duplicate(&mut self, id: TaskId) -> Option<TaskId> {
        let mut task = self.task(id)?.clone();
        let copy = self.allocate();
        task.id = copy;
        task.title.push_str(" (copy)");
        task.completed = false;
        self.tasks.insert(copy, task);
        self.reproject();
        Some(copy)
    }

    pub(crate) fn delete(&mut self, id: TaskId) -> bool {
        if self.tasks.remove(&id).is_none() {
            return false;
        }
        self.drafts.remove(&id);
        self.reproject();
        self.bump_editor();
        true
    }

    fn allocate(&mut self) -> TaskId {
        let id = TaskId(self.next_id);
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("task identity exhausted");
        id
    }

    fn validate_title(title: &str) -> Result<(), &'static str> {
        if title.trim().is_empty() {
            Err("Enter a task name.")
        } else {
            Ok(())
        }
    }

    fn reproject(&mut self) {
        self.order_input_revision = self
            .order_input_revision
            .checked_add(1)
            .expect("data revision exhausted");
        if self.current.is_some_and(|id| !self.contains_visible(id)) {
            self.current = None;
            self.bump_editor();
        }
    }

    fn bump_editor(&mut self) {
        self.editor_revision = self
            .editor_revision
            .checked_add(1)
            .expect("editor revision exhausted");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn planner() -> Planner {
        Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())
    }

    #[test]
    fn inspector_edits_follow_effective_completion_without_losing_drafts() {
        let mut model = planner();
        let id = TaskId(19);
        let original = model.task(id).unwrap().clone();
        let due = original.due + Duration::days(2);
        let edits = || [
            Edit::Title("Pending task".into()),
            Edit::Project(ProjectId::ALL[0]),
            Edit::Priority(Priority::High),
            Edit::Color([15, 80, 180]),
            Edit::Due(due),
            Edit::Estimate(120),
            Edit::Tags(vec![TagId::Work]),
            Edit::Notes("Pending notes".into()),
        ];
        assert!(original.completed);
        let revision = model.editor_revision();
        for edit in edits() {
            assert!(!model.edit(id, edit));
        }
        assert_eq!(model.editor_revision(), revision);
        assert!(!model.has_draft(id));
        assert!(model.edit(id, Edit::Completed(false)));
        for edit in edits() {
            assert!(model.edit(id, edit));
        }
        let mut expected = model.draft(id).unwrap().clone();
        assert_eq!(expected.title, "Pending task");
        assert_eq!(expected.project, ProjectId::ALL[0]);
        assert_eq!(expected.priority, Priority::High);
        assert_eq!(expected.color, [15, 80, 180]);
        assert_eq!(expected.due, due);
        assert_eq!(expected.estimate, 120);
        assert_eq!(expected.tags, [TagId::Work]);
        assert_eq!(expected.notes, "Pending notes");
        assert!(model.edit(id, Edit::Completed(true)));
        expected.completed = true;
        assert_eq!(model.draft(id), Some(&expected));
        for edit in edits() {
            assert!(!model.edit(id, edit));
        }
        assert!(!model.edit(id, Edit::Notes("Stale notes".into())));
        assert_eq!(model.draft(id), Some(&expected));
        assert_eq!(model.task(id), Some(&original));
        model.cancel(id);
        assert_eq!(model.draft(id), Some(&original));
        assert!(!model.has_draft(id));
        assert!(model.complete(id, false));
        assert!(model.edit(id, Edit::Due(due)));
    }

    #[test]
    fn priority_cell_reconciles_only_priority_and_removes_only_equal_draft() {
        let mut model = planner();
        let id = TaskId(11);
        model.edit(id, Edit::Priority(Priority::Low));
        assert!(model.set_priority(id, Priority::Normal));
        assert!(!model.has_draft(id));
        assert_eq!(model.task(id).unwrap().priority, Priority::Normal);
        model.edit(id, Edit::Title("Pending title".into()));
        model.edit(id, Edit::Priority(Priority::Low));
        model.edit(id, Edit::Notes("Pending notes".into()));
        model.set_priority(id, Priority::High);
        let draft = model.draft(id).unwrap();
        assert_eq!(draft.priority, Priority::High);
        assert_eq!(draft.title, "Pending title");
        assert_eq!(draft.notes, "Pending notes");
        assert_ne!(model.task(id).unwrap().title, draft.title);
        model.cancel(id);
        assert_eq!(model.task(id).unwrap().priority, Priority::High);
        assert!(!model.set_priority(TaskId(999), Priority::Low));
    }

    #[test]
    fn completed_task_refuses_direct_priority_with_pending_reopen() {
        let mut model = planner();
        let id = TaskId(11);
        assert!(model.edit(id, Edit::Notes("Pending notes".into())));
        assert!(model.complete(id, true));
        assert!(model.edit(id, Edit::Completed(false)));
        let committed = model.task(id).unwrap().clone();
        let draft = model.draft(id).unwrap().clone();
        let revisions = (model.editor_revision(), model.order_input_revision());

        assert!(!model.set_priority(id, Priority::Low));
        assert!(!model.set_priority(id, committed.priority));
        assert_eq!(model.task(id), Some(&committed));
        assert_eq!(model.draft(id), Some(&draft));
        assert_eq!((model.editor_revision(), model.order_input_revision()), revisions);

        model.apply(id).unwrap();
        assert_eq!(model.task(id), Some(&draft));
        assert!(model.set_priority(id, Priority::Low));
        assert_eq!(model.task(id).unwrap().notes, "Pending notes");
    }

    #[test]
    fn due_cell_reconciles_only_due_and_preserves_pending_draft() {
        let mut model = planner();
        let id = TaskId(11);
        let due = model.today() + Duration::days(2);
        model.edit(id, Edit::Due(due));
        assert!(model.set_due(id, due));
        assert!(!model.has_draft(id));
        model.edit(id, Edit::Title("Pending title".into()));
        model.edit(id, Edit::Notes("Pending notes".into()));
        model.edit(id, Edit::Due(due + Duration::days(1)));
        assert!(model.set_due(id, due + Duration::days(3)));
        let draft = model.draft(id).unwrap();
        assert_eq!(draft.due, due + Duration::days(3));
        assert_eq!(draft.title, "Pending title");
        assert_eq!(draft.notes, "Pending notes");
        assert_eq!(model.task(id).unwrap().title, "Update portfolio");
        model.cancel(id);
        assert_eq!(model.task(id).unwrap().due, due + Duration::days(3));
        assert!(!model.set_due(TaskId(999), due));
    }

    #[test]
    fn clearing_current_preserves_pending_draft_and_same_identity_reopens() {
        let mut model = planner();
        let id = TaskId(11);
        model.select(id);
        model.edit(id, Edit::Notes("Pending notes".into()));
        let committed = model.task(id).unwrap().clone();
        let before = model.editor_revision();
        assert!(model.clear_current());
        assert_eq!(model.current(), None);
        assert!(model.editor_revision() > before);
        assert_eq!(model.task(id).unwrap(), &committed);
        assert_eq!(model.draft(id).unwrap().notes, "Pending notes");
        let unchanged = model.editor_revision();
        assert!(!model.clear_current());
        assert_eq!(model.editor_revision(), unchanged);
        model.select(id);
        assert_eq!(model.current(), Some(id));
        assert_eq!(model.draft(id).unwrap().notes, "Pending notes");
    }

    #[test]
    fn counts_and_independent_filters() {
        let mut planner = planner();
        assert_eq!(
            planner.counts(),
            Counts {
                total: 72,
                today: 6,
                overdue: 2,
                completed: 28
            }
        );
        assert_eq!(planner.ordered_ids(&[]).len(), 72);
        assert_eq!(planner.current(), None);
        planner.filter(|f| f.project = ProjectScope::Group(ProjectGroup::Work));
        planner.filter(|f| f.status = StatusFilter::Open);
        planner.filter(|f| f.date = DateFilter::Today);
        assert_eq!(planner.ordered_ids(&[]), [TaskId(11)]);
        planner.filter(|f| f.project = ProjectScope::Leaf(ProjectId::Website));
        assert!(planner.ordered_ids(&[]).is_empty());
        assert_eq!(planner.current(), None);
        planner.filter(|f| f.project = ProjectScope::All);
        planner.filter(|f| f.status = StatusFilter::Completed);
        assert_eq!(planner.ordered_ids(&[]), [TaskId(3), TaskId(5), TaskId(19)]);
        assert_eq!(planner.current(), None);
        planner.filter(|f| f.status = StatusFilter::All);
        planner.filter(|f| f.date = DateFilter::Overdue);
        assert_eq!(planner.ordered_ids(&[]), [TaskId(1), TaskId(16)]);
    }

    #[test]
    fn upcoming_includes_days_one_through_seven_and_search_is_case_insensitive() {
        let mut planner = planner();
        let due = planner.today() + Duration::days(8);
        let id = planner
            .create("Eighth day".to_owned(), ProjectId::Home)
            .unwrap();
        planner.edit(id, Edit::Due(due));
        planner.apply(id).unwrap();
        planner.filter(|f| f.date = DateFilter::Upcoming);
        assert!(!planner.contains_visible(TaskId(11)));
        assert!(planner.contains_visible(TaskId(7)));
        assert!(planner.contains_visible(TaskId(18)));
        assert!(!planner.contains_visible(id));
        planner.filter(|f| f.date = DateFilter::Any);
        planner.filter(|f| f.query = "RuSt".into());
        assert_eq!(planner.ordered_ids(&[]), [TaskId(19), TaskId(21)]);
    }

    #[test]
    fn order_uses_typed_fields_and_keeps_current_identity() {
        let mut planner = planner();
        planner.select(TaskId(11));
        assert_eq!(
            &planner.ordered_ids(&[])[..3],
            [TaskId(9), TaskId(1), TaskId(22)]
        );
        let title = planner.ordered_ids(&[(SortField::Title, false)]);
        assert_eq!(title[0], TaskId(7));
        let high_first = planner.ordered_ids(&[(SortField::Priority, true)]);
        assert_eq!(&high_first[..3], [TaskId(1), TaskId(16), TaskId(11)]);
        assert_eq!(planner.current(), Some(TaskId(11)));
        let a = planner.create("Equal".into(), ProjectId::Home).unwrap();
        let b = planner.create("equal".into(), ProjectId::Website).unwrap();
        let sorted = planner.ordered_ids(&[(SortField::Title, false)]);
        assert!(sorted.iter().position(|id| *id == a) < sorted.iter().position(|id| *id == b));
    }

    #[test]
    fn draft_validation_cancel_and_apply_are_separate_from_committed_values() {
        let mut planner = planner();
        let id = TaskId(11);
        planner.edit(id, Edit::Title(" ".into()));
        assert_eq!(planner.apply(id), Err("Enter a task name."));
        assert_eq!(planner.draft(id).unwrap().title, " ");
        assert_eq!(planner.task(id).unwrap().title, "Update portfolio");
        assert!(planner.cancel(id));
        assert!(!planner.has_draft(id));
        planner.edit(id, Edit::Title("Portfolio refresh".into()));
        planner.edit(id, Edit::Project(ProjectId::Home));
        planner.filter(|f| f.project = ProjectScope::Group(ProjectGroup::Work));
        assert_eq!(planner.apply(id), Ok(true));
        assert_eq!(planner.task(id).unwrap().title, "Portfolio refresh");
        assert_eq!(planner.current(), None);
    }

    #[test]
    fn drafts_survive_filter_and_row_completion_synchronizes_only_completion() {
        let mut planner = planner();
        let id = TaskId(11);
        planner.edit(id, Edit::Notes("Draft notes".into()));
        planner.edit(id, Edit::Completed(true));
        planner.filter(|f| f.status = StatusFilter::Completed);
        assert_eq!(planner.current(), None);
        assert!(planner.has_draft(id));
        assert_eq!(planner.counts().completed, 28);
        planner.complete(id, true);
        assert_eq!(planner.draft(id).unwrap().notes, "Draft notes");
        assert!(planner.draft(id).unwrap().completed);
        assert_eq!(planner.counts().completed, 29);
        planner.filter(|f| f.status = StatusFilter::All);
        planner.select(id);
        assert_eq!(planner.current(), Some(id));
        planner.complete(id, false);
        assert!(!planner.draft(id).unwrap().completed);
        assert_eq!(planner.draft(id).unwrap().notes, "Draft notes");
    }

    #[test]
    fn creation_duplication_deletion_and_progress() {
        let mut planner = planner();
        assert!(planner.create(" ".into(), ProjectId::Home).is_err());
        let first = planner
            .create("New reading".into(), ProjectId::Rust)
            .unwrap();
        assert_eq!(first, TaskId(73));
        assert_eq!(planner.current(), Some(first));
        let task = planner.task(first).unwrap();
        assert_eq!(
            (task.due, task.priority, task.estimate, task.color),
            (
                planner.today(),
                Priority::Normal,
                60,
                ProjectId::Rust.color()
            )
        );
        assert!(!task.completed && task.tags.is_empty() && task.notes.is_empty());
        planner.complete(first, true);
        let copy = planner.duplicate(first).unwrap();
        assert_eq!(copy, TaskId(74));
        assert_ne!(copy, first);
        assert_eq!(planner.task(copy).unwrap().title, "New reading (copy)");
        assert!(!planner.task(copy).unwrap().completed);
        assert_eq!(planner.counts().progress(), 29.0 / 74.0);
        planner.edit(copy, Edit::Notes("Only this draft".into()));
        assert!(planner.delete(copy));
        assert!(!planner.has_draft(copy));
        assert!(planner.task(first).is_some());
        assert_eq!(planner.counts().progress(), 29.0 / 73.0);
    }
}
