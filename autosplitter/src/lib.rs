use asr::{future::next_tick, Process};

mod everest;
mod memory;
mod settings;
mod signatures;
mod splitter;
mod vanilla;

asr::async_main!(stable);

const TICKS_PER_SECOND: u32 = 120;

const INIT_ATTEMPTS: u32 = 10;

async fn init(process: &Process) -> Option<memory::GameState> {
    let mut logged = Vec::new();
    for _ in 0..INIT_ATTEMPTS {
        let failure = match memory::init(process) {
            Ok(state) => return Some(state),
            Err(failure) => failure,
        };
        if !logged.contains(&failure) {
            match failure {
                memory::Failure::NotFound => asr::print_message("Init failed, retrying"),
                memory::Failure::EverestVersion(version) => asr::print_message(&format!(
                    "Everest's auto splitter info version {version} isn't supported"
                )),
            }
            logged.push(failure);
        }
        for _ in 0..TICKS_PER_SECOND {
            next_tick().await;
        }
    }
    None
}

fn register_settings() {
    asr::settings::gui::add_title("_ui_heading", "Configure this auto splitter at:", 0);
    asr::settings::gui::add_title("_ui_url", "https://caeyo.github.io/celeste-autosplit", 1);
}

async fn main() {
    register_settings();

    loop {
        asr::print_message("Waiting for Celeste");
        let process = memory::wait_attach().await;
        asr::print_message("Attached to Celeste");

        process
            .until_closes(async {
                let Some(state) = init(&process).await else {
                    asr::print_message("Init failed, detaching");
                    return;
                };
                asr::print_message("Init OK");

                let mut splitter = splitter::Splitter::new();
                loop {
                    splitter.update(state.read(&process));
                    next_tick().await;
                }
            })
            .await;
    }
}
