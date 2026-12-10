use halcyon_application_tooling::{Command, create, parse};

fn main() {
    let result = parse(std::env::args_os().skip(1)).and_then(|command| match command {
        Command::Help => {
            println!("{}", halcyon_application_tooling::HELP);
            Ok(())
        }
        Command::Create(options) => {
            let project = create(options)?;
            println!("Created {}", project.path.display());
            println!("Package: {}", project.name);
            println!("Profile: desktop; rustc {}; Cargo {}; registry Halcyon {}", project.rust, project.cargo, project.halcyon);
            println!("Project creation is complete; it has not been built or launched.");
            println!("cd -- {}", halcyon_application_tooling::shell_quote(project.path.as_os_str()));
            println!("cargo build --locked --bin {}", project.name);
            println!("cargo run --locked --bin {}", project.name);
            Ok(())
        }
    });
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
