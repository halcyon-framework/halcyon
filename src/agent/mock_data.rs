// SPEC-HAL-319: Deterministic mock data for wireframing.
//
// Provides realistic-looking data for widgets during design-time
// composition. No RNG crate — uses a simple seeded LCG for variety.

/// Simple deterministic LCG for shuffling without external deps.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn pick<'a>(&mut self, items: &'a [&str]) -> &'a str {
        items[(self.next() as usize) % items.len()]
    }
}

const FIRST_NAMES: &[&str] = &[
    "Alice", "Bob", "Charlie", "Diana", "Edward", "Fiona", "George", "Hannah", "Ivan", "Julia",
    "Kevin", "Laura", "Michael", "Nina", "Oliver", "Paula", "Quinn", "Rachel", "Samuel", "Tanya",
    "Ulrich", "Victoria", "Walter", "Xena",
];

const LAST_NAMES: &[&str] = &[
    "Anderson",
    "Baker",
    "Clark",
    "Davis",
    "Evans",
    "Fisher",
    "Grant",
    "Harris",
    "Irving",
    "Johnson",
    "Klein",
    "Lambert",
    "Morgan",
    "Nelson",
    "O'Brien",
    "Palmer",
    "Quinn",
    "Roberts",
    "Smith",
    "Taylor",
    "Underwood",
    "Vance",
    "Wilson",
    "Young",
];

const STATUSES: &[&str] = &["Active", "Inactive", "Pending", "Suspended", "Archived"];

const DEPARTMENTS: &[&str] = &[
    "Engineering",
    "Design",
    "Marketing",
    "Sales",
    "Support",
    "Finance",
    "Legal",
    "Operations",
];

const FILE_NAMES: &[&str] = &[
    "README.md",
    "main.rs",
    "lib.rs",
    "config.toml",
    "schema.sql",
    "index.html",
    "styles.css",
    "app.js",
    "Dockerfile",
    "Makefile",
    "test_utils.rs",
    "mod.rs",
];

const FOLDER_NAMES: &[&str] = &[
    "src",
    "tests",
    "docs",
    "config",
    "scripts",
    "assets",
    "build",
    "data",
    "examples",
    "benches",
    "migrations",
    "templates",
    "public",
    "lib",
];

const CITIES: &[&str] = &[
    "New York",
    "London",
    "Tokyo",
    "Berlin",
    "Paris",
    "Sydney",
    "Toronto",
    "Singapore",
    "Amsterdam",
    "San Francisco",
    "Zurich",
    "Seoul",
];

const LOREM: &[&str] = &[
    "Lorem ipsum dolor sit amet",
    "Consectetur adipiscing elit",
    "Sed do eiusmod tempor incididunt",
    "Ut labore et dolore magna aliqua",
    "Duis aute irure dolor in reprehenderit",
    "Excepteur sint occaecat cupidatat",
    "Nemo enim ipsam voluptatem",
    "Neque porro quisquam est",
];

/// Generate N full names.
pub fn names(count: usize, seed: u64) -> Vec<String> {
    let mut rng = Lcg::new(seed);
    (0..count)
        .map(|_| format!("{} {}", rng.pick(FIRST_NAMES), rng.pick(LAST_NAMES)))
        .collect()
}

/// Generate N email addresses.
pub fn emails(count: usize, seed: u64) -> Vec<String> {
    let mut rng = Lcg::new(seed);
    let domains = ["example.com", "test.org", "mock.io", "demo.dev"];
    (0..count)
        .map(|_| {
            let first = rng.pick(FIRST_NAMES).to_lowercase();
            let last = rng.pick(LAST_NAMES).to_lowercase();
            let domain = rng.pick(&domains);
            format!("{}.{}@{}", first, last, domain)
        })
        .collect()
}

/// Generate a flat list of items for a given domain.
pub fn list_items(domain: &str, count: usize, seed: u64) -> Vec<String> {
    let mut rng = Lcg::new(seed);
    match domain {
        "names" => names(count, seed),
        "emails" => emails(count, seed),
        "statuses" => (0..count).map(|_| rng.pick(STATUSES).to_string()).collect(),
        "departments" => (0..count)
            .map(|_| rng.pick(DEPARTMENTS).to_string())
            .collect(),
        "cities" => (0..count).map(|_| rng.pick(CITIES).to_string()).collect(),
        "files" => (0..count)
            .map(|_| rng.pick(FILE_NAMES).to_string())
            .collect(),
        "lorem" => (0..count).map(|_| rng.pick(LOREM).to_string()).collect(),
        _ => (0..count).map(|i| format!("Item {}", i + 1)).collect(),
    }
}

/// Generate hierarchical data as a nested JSON value.
/// Returns a tree with `depth` levels and `breadth` children per node.
/// Useful for TreeView, PropertyEditor, file browser wireframes.
pub fn tree(depth: usize, breadth: usize, seed: u64) -> serde_json::Value {
    let mut rng = Lcg::new(seed);
    build_tree_node(&mut rng, depth, breadth, 0)
}

fn build_tree_node(rng: &mut Lcg, depth: usize, breadth: usize, level: usize) -> serde_json::Value {
    if depth == 0 {
        // Leaf node — file
        return serde_json::json!({
            "label": rng.pick(FILE_NAMES),
            "type": "file",
        });
    }

    let folder_name = rng.pick(FOLDER_NAMES);
    let child_count = (rng.next() as usize % breadth).max(1);
    let children: Vec<serde_json::Value> = (0..child_count)
        .map(|_| build_tree_node(rng, depth - 1, breadth, level + 1))
        .collect();

    serde_json::json!({
        "label": folder_name,
        "type": "folder",
        "children": children,
    })
}

/// Generate table data: rows of (name, department, city, status).
pub fn table_rows(count: usize, seed: u64) -> Vec<serde_json::Value> {
    let mut rng = Lcg::new(seed);
    (0..count)
        .map(|_| {
            serde_json::json!({
                "name": format!("{} {}", rng.pick(FIRST_NAMES), rng.pick(LAST_NAMES)),
                "department": rng.pick(DEPARTMENTS),
                "city": rng.pick(CITIES),
                "status": rng.pick(STATUSES),
            })
        })
        .collect()
}

/// Generate ComboBox / dropdown options for a given domain.
pub fn options(domain: &str) -> Vec<String> {
    match domain {
        "statuses" => STATUSES.iter().map(|s| s.to_string()).collect(),
        "departments" => DEPARTMENTS.iter().map(|s| s.to_string()).collect(),
        "cities" => CITIES.iter().map(|s| s.to_string()).collect(),
        "bool" => vec!["Yes".into(), "No".into()],
        "priority" => vec![
            "Low".into(),
            "Medium".into(),
            "High".into(),
            "Critical".into(),
        ],
        "size" => vec![
            "Small".into(),
            "Medium".into(),
            "Large".into(),
            "Extra Large".into(),
        ],
        _ => vec!["Option A".into(), "Option B".into(), "Option C".into()],
    }
}
