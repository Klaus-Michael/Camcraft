//! Native startup for the windowed shell.
//! Provenance: our own code, moved unchanged from `shell_window.rs` for the 400-line file split.

use winit::event_loop::{ControlFlow, EventLoop};

use super::{gpu, Shell};

/// The windowed shell (the `--ui egui` entry without `--headless`); returns
/// the process exit code.
pub(crate) fn run_windowed(pick: gpu::GpuPick, want: Option<String>, mcp_port: Option<u16>, mcp_idle: std::time::Duration, files: &[String], start: crate::cli_options::StartMode, read_only: bool) -> i32 {
    #[cfg(target_os = "windows")]
    winit::platform::windows::set_touchpad_wheels(true);
    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(err) => {
            diag_warn!("cannot create event loop: {err}");
            return 1;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    // #144: macOS's terminate path (Cmd+Q, the app menu's Quit) asks
    // through the guarded Quit instead of ending the process.
    let _ = super::super::os_quit::install();
    let mut shell = Shell::new(pick, want);
    shell.start = start;
    // #2462: a file named on the command line goes through the same
    // import / open command as the dialogs, on the first frame.
    crate::launch_file::queue(&mut shell.state, files, read_only);
    // #7552 / #2384: reopen the last open saved project when no file is
    // named; otherwise show the start page.
    if !crate::reopen::at_start_default(&mut shell.state, files) {
        super::super::home::at_start(&mut shell.state, files);
    }
    // #1946: wake the Wait event loop whenever the AI chat worker queues
    // an event or dispatches an in-process MCP request.
    let ai_proxy = event_loop.create_proxy();
    shell.state.set_ai_wake(std::sync::Arc::new(move || {
        let _ = ai_proxy.send_event(());
    }));
    // #2428: check GitHub for a newer release once per day on native startup.
    let update_proxy = event_loop.create_proxy();
    shell.state.start_update_check(std::sync::Arc::new(move || {
        let _ = update_proxy.send_event(());
    }));
    // #6717: the 3D mouse reader wakes the Wait event loop while the cap
    // is deflected. Its own thread, started once; off Windows nothing
    // starts and the waker is dropped.
    let mouse_proxy = event_loop.create_proxy();
    crate::egui_app::space_mouse::install(std::sync::Arc::new(move || {
        let _ = mouse_proxy.send_event(());
    }));
    // #183: the opt-in live MCP server. Its waker posts an empty user
    // event, which wakes the idle loop for a frame that answers the call.
    if let Some(port) = mcp_port {
        let proxy = event_loop.create_proxy();
        let wake: camcraft_app::mcp::Wake = Box::new(move || {
            let _ = proxy.send_event(());
        });
        match camcraft_app::mcp::Inbox::listen_with_idle(port, wake, mcp_idle) {
            Ok(inbox) => {
                if let Some(addr) = inbox.addr() {
                    diag_warn!("mcp: listening on {addr} (connect with: camcraft-cli mcp --connect {addr})");
                }
                shell.state.mcp = Some(inbox);
            }
            Err(err) => {
                diag_warn!("mcp: cannot listen on 127.0.0.1:{port}: {err}");
                shell.state.fail("MCP server", "MCP server not started", format!("127.0.0.1:{port}: {err}"));
            }
        }
    }
    // #3751: the UI link for `camcraft-cli --ui`, on by default. A window
    // without it still runs; the status line says why.
    let link_env = std::env::var(camcraft_app::mcp::link::OFF_ENV).ok();
    if camcraft_app::mcp::link::enabled(link_env.as_deref()) {
        match camcraft_app::mcp::link::dir() {
            Some(dir) => {
                let proxy = event_loop.create_proxy();
                let wake: camcraft_app::mcp::Wake = Box::new(move || {
                    let _ = proxy.send_event(());
                });
                match camcraft_app::mcp::Inbox::link_with_timeouts(&dir, wake, mcp_idle, camcraft_app::mcp::HELLO_TIMEOUT) {
                    Ok(inbox) => shell.state.ui_link = Some(inbox),
                    Err(err) => {
                        diag_warn!("ui link: cannot open in {}: {err}", dir.display());
                        shell.state.fail("CLI link", "CLI link not started", err.to_string());
                    }
                }
            }
            None => diag_warn!("ui link: no user folder for the link file; camcraft-cli --ui cannot reach this window"),
        }
    }
    let code = match event_loop.run_app(&mut shell) {
        Ok(()) => shell.exit_code,
        Err(err) => {
            diag_warn!("event loop failed: {err}");
            1
        }
    };
    shell.shutdown();
    code
}
