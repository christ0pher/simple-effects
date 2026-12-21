//! `simple_effects_editor`: the editor over the built-in effects (`--help` for the flags), and
//! `simple_effects_editor ctl …`, the command line of its control server (`ctl --help`), and
//! `simple_effects_editor bake …`, the flipbook baker (`bake --help`), and
//! `simple_effects_editor kit …`, the library's capabilities for agents (`kit --help`).

use simple_effects_editor::{EditorConfig, config::HELP, run};

fn main() -> bevy::app::AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `simple_effects_editor ctl …`: the control server's command line (SFX-038).
    // `simple_effects_editor bake …`: a flipbook atlas of an effect file (SFX-129).
    if args.first().map(String::as_str) == Some("bake") {
        std::process::exit(simple_effects_editor::bake::main(args[1..].to_vec()));
    }
    // `simple_effects_editor kit …`: the library's capabilities, no editor needed (SFX-302).
    if args.first().map(String::as_str) == Some("kit") {
        std::process::exit(simple_effects_editor::kit::main(args[1..].to_vec()));
    }
    if args.first().map(String::as_str) == Some("ctl") {
        std::process::exit(simple_effects_editor::control::cli::main(
            args[1..].to_vec(),
        ));
    }
    match EditorConfig::parse(args) {
        Ok(Some(mut config)) => {
            // The built-in effects' showcase opens on the flame (the picker lists every
            // effect, the test presets included).
            if config.effect.is_none() && config.load.is_empty() {
                config.effect = Some(bevy_simple_effects::effects::thruster_flame::NAME.into());
            }
            run(config, |_| {})
        }
        Ok(None) => {
            println!("{HELP}");
            bevy::app::AppExit::Success
        }
        Err(e) => {
            eprintln!("simple_effects_editor: {e}");
            std::process::exit(2);
        }
    }
}
