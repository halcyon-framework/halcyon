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
        (Home, "Rotate pantry stock", 12, Normal, false, 30),
        (Home, "Measure hallway shelves", 14, Low, true, 20),
        (Home, "Replace hallway bulbs", 16, Normal, true, 25),
        (Home, "Copy photos to the archive", 18, High, false, 60),
        (Home, "Refresh emergency kit", 20, High, false, 45),
        (Home, "Plan balcony planting", 22, Low, false, 40),
        (Home, "Label storage boxes", 24, Low, true, 20),
        (Home, "Wash the winter blankets", 27, Normal, false, 45),
        (Shopping, "Refill the spice rack", 11, Normal, true, 20),
        (Shopping, "Restock tea", 13, Low, false, 15),
        (Shopping, "Find a desk lamp", 15, Normal, false, 30),
        (Shopping, "Compare bicycle locks", 17, High, false, 45),
        (Shopping, "Pick up batteries", 19, Low, true, 15),
        (Shopping, "Choose a birthday card", 22, Normal, false, 20),
        (Shopping, "Replace worn dish towels", 25, Low, true, 20),
        (Shopping, "Check winter shoe sizes", 28, Normal, false, 30),
        (
            Portfolio,
            "Collect launch screenshots",
            11,
            Normal,
            true,
            45,
        ),
        (Portfolio, "Draft a project intro", 14, High, false, 60),
        (
            Portfolio,
            "Polish case study captions",
            16,
            Normal,
            false,
            45,
        ),
        (Portfolio, "Check portfolio links", 18, Normal, true, 20),
        (Portfolio, "Crop cover thumbnails", 20, Low, true, 30),
        (Portfolio, "Choose a cover layout", 23, Normal, false, 60),
        (Portfolio, "Review accessibility notes", 25, High, false, 45),
        (Portfolio, "Export a PDF portfolio", 29, Normal, false, 30),
        (Website, "Check navigation links", 11, Normal, true, 30),
        (Website, "Review the contact form", 13, High, false, 45),
        (Website, "Set alt text for images", 15, Normal, true, 30),
        (Website, "Compress hero images", 17, Normal, false, 45),
        (Website, "Clean up old redirects", 19, Low, true, 30),
        (Website, "Review page titles", 22, Low, false, 30),
        (Website, "Check the mobile footer", 26, High, false, 45),
        (
            Website,
            "Write the next release update",
            30,
            Normal,
            false,
            60,
        ),
        (Rust, "Review ownership notes", 12, Normal, true, 30),
        (Rust, "Practice iterator adapters", 14, Normal, true, 45),
        (Rust, "Compare enum layouts", 16, Low, false, 30),
        (Rust, "Implement a small parser", 18, High, false, 90),
        (Rust, "Write tests for edge cases", 21, High, true, 60),
        (
            Rust,
            "Read the error handling chapter",
            23,
            Normal,
            false,
            45,
        ),
        (Rust, "Explore lifetime bounds", 25, Normal, false, 60),
        (Rust, "Review the example API", 29, Low, false, 30),
        (Graphics, "Sketch camera angles", 12, Normal, true, 45),
        (Graphics, "Review material samples", 15, Low, true, 30),
        (Graphics, "Set up a light rig", 17, High, false, 60),
        (
            Graphics,
            "Compare tone mapping curves",
            19,
            Normal,
            false,
            60,
        ),
        (Graphics, "Render a turntable", 21, Normal, false, 90),
        (Graphics, "Make a shadow study", 23, Normal, true, 45),
        (Graphics, "Save the final color presets", 27, Low, false, 30),
        (Graphics, "Record render timings", 32, High, false, 45),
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
