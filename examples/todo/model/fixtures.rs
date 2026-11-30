use super::{Priority, ProjectId, TagId, Task, TaskId};
use chrono::{Duration, NaiveDate};

pub(super) fn tasks(today: NaiveDate) -> impl Iterator<Item = Task> {
    use Priority::{High, Low, Normal};
    use ProjectId::{Graphics, Home, Portfolio, Rust, Shopping, Website};

    [
        (Home, "Review expenses", -2, High, false, 60),
        (Home, "Clean workspace", 4, Low, true, 30),
        (Home, "Organize photos", 0, Low, true, 45),
        (Home, "Check household supplies", 5, Normal, false, 20),
        (Shopping, "Buy supplies", 0, Low, true, 30),
        (Shopping, "Order printer paper", 2, Low, false, 15),
        (Shopping, "Buy groceries", 1, Normal, false, 45),
        (Shopping, "Compare headphones", 10, Low, false, 30),
        (Shopping, "Pick up package", -3, Normal, true, 20),
        (Shopping, "Prepare shopping list", 3, Low, true, 15),
        (Portfolio, "Update portfolio", 0, High, false, 120),
        (
            Portfolio,
            "Review project screenshots",
            2,
            Normal,
            false,
            45,
        ),
        (Portfolio, "Select best projects", -1, Normal, true, 60),
        (Portfolio, "Write project summary", 5, High, false, 90),
        (Portfolio, "Check contact details", 6, Low, true, 15),
        (Website, "Send documents", -1, High, false, 30),
        (Website, "Update website", 1, High, false, 90),
        (Website, "Review page copy", 7, Normal, true, 45),
        (Rust, "Read Rust guide", 0, Normal, true, 60),
        (Rust, "Review notes", 0, Normal, false, 30),
        (Rust, "Complete Rust exercise", 2, Normal, false, 60),
        (Rust, "Save useful references", -2, Low, true, 20),
        (Graphics, "Study shaders", 4, Normal, false, 60),
        (Graphics, "Sketch a scene", 0, Normal, false, 45),
    ]
    .into_iter()
    .enumerate()
    .map(
        move |(index, (project, title, offset, priority, completed, estimate))| {
            let id = TaskId(index as u64 + 1);
            let portfolio = id == TaskId(11);
            Task {
                id,
                title: title.to_owned(),
                project,
                priority,
                completed,
                due: today + Duration::days(offset),
                estimate,
                color: if portfolio {
                    [196, 161, 106]
                } else {
                    project.color()
                },
                tags: if portfolio {
                    vec![TagId::Design, TagId::Work]
                } else {
                    vec![project.group().tag()]
                },
                notes: if portfolio {
                    "Add recent projects and update screenshots.".into()
                } else {
                    String::new()
                },
            }
        },
    )
}
