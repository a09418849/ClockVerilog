//! Use Yosys itself for RTL lowering and bit numbering. No intermediate files.
use clockverilog::{ast::PortKind, metadata, Output};
use std::io::Write;
use std::process::{Command, Stdio};

fn input(design: &Output) -> String {
    let mut rtl = String::new();
    for name in &design.metadata.externals {
        let ports = design.metadata.ports[name]
            .iter()
            .map(|p| {
                let direction = match p.kind {
                    PortKind::Input | PortKind::InClock | PortKind::InReset => "input",
                    PortKind::Output | PortKind::OutClock | PortKind::OutReset => "output",
                    PortKind::Inout => "inout",
                };
                let range = if p.width > 1 {
                    format!("[{}:0] ", p.width - 1)
                } else {
                    String::new()
                };
                format!("{direction} wire {range}{}", p.name)
            })
            .collect::<Vec<_>>();
        rtl.push_str(&format!(
            "(* blackbox *) module {name}({}); endmodule\n",
            ports.join(", ")
        ));
    }
    rtl.push_str(&design.verilog);
    rtl
}

pub fn export(design: &Output) -> Result<String, String> {
    let rtl = input(design);
    let mut child = Command::new("yosys")
        .args(["-q", "-f", "verilog", "-p", "proc -noopt; write_json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("JSON export requires yosys on PATH: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    // Drain both output pipes while streaming large designs to the frontend.
    let (result, sent) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(rtl.as_bytes()));
        (child.wait_with_output(), writer.join())
    });
    let result = result.map_err(|e| format!("waiting for yosys: {e}"))?;
    eprint!("{}", String::from_utf8_lossy(&result.stderr));
    if !result.status.success() {
        return Err(format!("yosys failed ({})", result.status));
    }
    sent.map_err(|_| "yosys input thread failed")?
        .map_err(|e| format!("writing to yosys: {e}"))?;
    let mut netlist = String::from_utf8(result.stdout).map_err(|e| format!("yosys output: {e}"))?;
    let end = netlist.trim_end().len();
    if !netlist.trim_start().starts_with('{')
        || !netlist.trim_end().ends_with('}')
        || !netlist.contains("\"modules\"")
    {
        return Err("expected a Yosys JSON netlist".into());
    }
    netlist.truncate(end - 1);
    netlist.push_str(",\n  \"clockverilog\": ");
    netlist.push_str(&metadata::yosys_extension(&design.metadata));
    netlist.push_str("}\n");
    Ok(netlist)
}
