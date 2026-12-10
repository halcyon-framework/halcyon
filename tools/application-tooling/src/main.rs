use halcyon_application_tooling::{Command, Placement, Profile, create, parse};

fn main() {
    let result = parse(std::env::args_os().skip(1)).and_then(|command| match command {
        Command::Help => {
            println!("{}", halcyon_application_tooling::HELP);
            println!("adopt <root> --placement main --package <package> --bin <binary> [--plan] [--rust 1.100.1] [--halcyon 0.280.0-beta] [--offline]");
            println!("adopt <root> --placement member --package <new-package> --member <relative-path> [--profile desktop|web] [--default-member <existing-path>]... [--plan] [--rust 1.100.1] [--halcyon 0.280.0-beta] [--offline]");
            println!("package <build-record.json> --output <new-directory>\nBuilds an unsigned local-system macOS arm64 or Debian 13 amd64 development package from existing files; never builds, launches or installs app code.");
            Ok(())
        }
        Command::Package(options) => {
            let artifact=halcyon_application_tooling::package(options)?;
            println!("Created development package: {}",artifact.archive.display());
            println!("Descriptor: {}\nArchive: {} bytes, SHA-256 {}",artifact.descriptor.display(),artifact.archive_length,artifact.archive_sha256);
            println!("Unsigned development output only. No installation, release signing or publication was performed.");
            if let Some(path)=artifact.retained_stage {println!("Staging cleanup lost custody; retained exact directory: {}\n{}",path.display(),artifact.cleanup_notice.unwrap_or_default());}
            Ok(())
        }
        Command::Adopt(options) => {
            let only_plan = options.plan;
            let plan = halcyon_application_tooling::plan_adoption(options)?;
            let summary = if only_plan { plan.summary().clone() } else { plan.apply()? };
            println!(
                "{} {} / {}",
                if summary.already_attached {
                    "Already attached (no-op):"
                } else if only_plan {
                    "Read-only plan:"
                } else {
                    "Adopted:"
                },
                summary.package,
                summary.binary
            );
            println!("Root: {}\nSource: {}\nRust/Cargo: 1.100.1; registry Halcyon 0.280.0-beta", summary.root.display(), summary.source.display());
            println!("Compiler: {}\nCargo: {}", summary.rustc.display(), summary.cargo.display());
            println!("Graph: +{} packages, +{} named edges; baseline preserved", summary.added_packages, summary.added_edges);
            for path in summary.changed {
                println!("{}", path.display());
            }
            println!("No application was built or launched.\ncd -- {}", halcyon_application_tooling::shell_quote(summary.root.as_os_str()));
            if summary.lock_present {
                if summary.placement == Placement::Main { println!(
                    "cargo build --locked --bin {}\ncargo run --locked --bin {}",
                    halcyon_application_tooling::shell_quote(summary.binary.as_ref()),
                    halcyon_application_tooling::shell_quote(summary.binary.as_ref())
                ); } else {
                    println!("Member profile: {}",summary.profile);
                    let name=halcyon_application_tooling::shell_quote(summary.package.as_ref());
                    match summary.profile {
                        Profile::Desktop => println!("cargo build --locked -p {name} --bin {name}\ncargo run --locked -p {name} --bin {name}"),
                        Profile::Web => {
                            println!("CMAKE=cmake cargo build --locked -p {name} --target wasm32-unknown-unknown --target-dir target --lib");
                            println!("Export stem: {}; follow the member README for pinned wasm-bindgen and loopback serving.",summary.binary);
                        }
                    }
                }
            } else {
                println!("No live Cargo.lock was created. Locked build/run commands require a retained live lockfile.");
            }
            if summary.placement == Placement::Main { println!("The opt-in launch predicate and arguments remain application-owned."); }
            else { println!("The previous workspace root launch was checked; the new application is selected explicitly."); }
            Ok(())
        }
        Command::Create(options) => {
            let project = create(options)?;
            println!("Created {}", project.path.display());
            println!("Package: {}", project.name);
            println!("Profile: {}; rustc {}; Cargo {}; registry Halcyon {}", project.profile, project.rust, project.cargo, project.halcyon);
            println!("Project creation is complete; it has not been built or launched.");
            println!("cd -- {}", halcyon_application_tooling::shell_quote(project.path.as_os_str()));
            match project.profile {
                Profile::Desktop => {
                    println!("cargo build --locked --bin {}", project.name);
                    println!("cargo run --locked --bin {}", project.name);
                }
                Profile::Web => {
                    println!("CMAKE=cmake cargo build --locked --target wasm32-unknown-unknown --target-dir target --lib");
                    println!("Export stem: {}; follow README.md for pinned wasm-bindgen and loopback serving.", project.target);
                }
            }
            Ok(())
        }
    });
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
