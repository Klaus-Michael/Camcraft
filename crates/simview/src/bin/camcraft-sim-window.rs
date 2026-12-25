//! `camcraft-sim-window` (#2587): `camcraft-sim check` in a window. Build
//! and run it with
//! `cargo run -p camcraft-simview --features window --bin camcraft-sim-window -- <check arguments>`.
//! Provenance: our own tool over eframe's documented native runner.

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;

use camcraft_simview::check::args::{self, Parsed};
use camcraft_simview::viewer::{Job, load};
use camcraft_simview::window::Window;
use camcraft_simview::{EXIT_BAD_INPUT, EXIT_NOT_JUDGED, EXIT_OK};

struct App {
    window: Window,
    exit: Rc<Cell<u8>>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.window.draw(ui);
        self.exit.set(self.window.exit_code());
    }
}

fn die(msg: &str) -> ExitCode {
    eprintln!("camcraft-sim-window: {msg}");
    ExitCode::from(EXIT_BAD_INPUT)
}

fn main() -> ExitCode {
    camcraft_simview::log_init();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let a = match args::parse(&raw) {
        Ok(Parsed::Run(a)) => a,
        Ok(Parsed::Help) => {
            println!(
                "camcraft-sim-window takes the arguments of `camcraft-sim check` and shows the result in a window.\n\
                 It exits with the code of the check when the window closes (3 if the check had not ended).\n"
            );
            print!("{}", args::USAGE);
            return ExitCode::from(EXIT_OK);
        }
        Err(e) => return die(&e),
    };
    let exit = Rc::new(Cell::new(EXIT_NOT_JUDGED));
    let shared = Rc::clone(&exit);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("camcraft-sim").with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    let ran = eframe::run_native(
        "camcraft-sim-window",
        options,
        Box::new(move |_| {
            let path = a.program.clone();
            let window = Window::new(path, Job::spawn(move || load(&a)));
            Ok(Box::new(App { window, exit: shared }))
        }),
    );
    match ran {
        Ok(()) => ExitCode::from(exit.get()),
        Err(e) => die(&format!("the window did not open: {e}")),
    }
}
