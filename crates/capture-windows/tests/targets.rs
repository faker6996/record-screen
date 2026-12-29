#![cfg(target_os = "windows")]
#[test]
fn print_targets() {
    let started = std::time::Instant::now();
    let targets = capture_windows::list_capture_targets();
    let targets_ms = started.elapsed().as_millis();
    let started = std::time::Instant::now();
    let inputs = capture_windows::list_audio_inputs();
    println!("targets in {targets_ms} ms, inputs in {} ms", started.elapsed().as_millis());
    for target in targets {
        println!("NEW {} | {} | {}", target.id, target.label, target.description);
    }
    for input in inputs {
        println!("INPUT {} | {}", input.id, input.label);
    }
}
