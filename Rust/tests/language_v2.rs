use clockverilog::{compile, metadata, Options, Output};
fn run(s: &str) -> Output {
    compile(s, &Options::default()).unwrap_or_else(|e| panic!("{}", e.render("unit.cv", s)))
}
fn reject(s: &str, code: &str) {
    let err = compile(s, &Options::default()).unwrap_err();
    let text = err.render("test.cv", s);
    assert_eq!(err.code, code, "{text}");
    assert!(text.matches("= help:").count() <= 3);
}
const SRC: &str = include_str!("../tutorial/controls.cv");
fn wrap(body: &str) -> String {
    format!("module m(inclk c; inclk b; inrst rst; input x @(posedge c); input y @(posedge b);); {body} endmodule")
}
#[test]
fn reset_contract() {
    let o = compile(
        SRC,
        &Options {
            fanout: 64,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(o.verilog.contains("rf_q_word_3[7:0] <= 8'd0;"));
    assert_eq!(o.metadata.reset_connections.len(), 3);
    assert_eq!(
        o.warnings
            .iter()
            .filter(|x| x.contains("W_RESET_FORCE"))
            .count(),
        2
    );
    assert!(o.metadata.syncs.is_empty());
    let s = metadata::sdc(&o.metadata, "controls").unwrap();
    assert!(!s.contains("set_false_path"));
    assert!(s.contains("setup/hold") && s.contains("recovery/removal"));
    assert!(o.verilog.contains("or negedge rst_n)"));
    reject(
        &SRC.replace("statrst !rst_n.force", "statrst rst_n.force"),
        "RESET_POLARITY",
    );
    reject(
        &SRC.replace("!rst_n.force", "!rst_n.force()"),
        "RESET_FORCE",
    );
    reject(
        &SRC.replace("!rst_n.force) begin", "!rst_n.force || we) begin"),
        "RESET_FORCE",
    );
    reject(&wrap("wire a = rst.force;"), "RESET_FORCE");
    reject(
        &wrap("reg a @(posedge c); if (x.force) a.d=1'b0;"),
        "RESET_TYPE",
    );
    reject(
        &wrap("reg a @(posedge c); if(x) if(rst.force) a.d=1'b0;"),
        "RESET_FORCE",
    );
}
#[test]
fn scoped_labels_and_merged_cases() {
    let f="fsm s @(posedge c) begin statrst rst.sync -> IDLE; case IDLE ('b0) begin if(x) -> RUN; end case RUN ('b1) begin end default : IDLE; endfsm";
    let both = wrap(&format!("{f} {}", f.replace("fsm s ", "fsm t ")));
    let v = run(&both).verilog;
    assert!(v.contains("s_IDLE") && v.contains("t_IDLE"));
    reject(
        &both.replace("endmodule", "wire w=IDLE; endmodule"),
        "FORWARD_REF",
    );
    reject(&wrap(&f.replace("endfsm", "end")), "FSM_END");
    reject(&wrap("fsm s @(posedge c); s begin end"), "FSM_DECL");
    let v = run(include_str!("../examples/onehot.cv")).verilog;
    for guard in ["start", "cancel", "finish"] {
        assert_eq!(v.matches(&format!("if ({guard})")).count(), 1);
    }
    let v = compile(
        include_str!("../examples/apb_master.cv"),
        &Options {
            fanout: 256,
            ..Options::default()
        },
    )
    .unwrap()
    .verilog;
    assert_eq!(v.matches("case (state_apb_cur)").count(), 1);
}
#[test]
fn separate_sensitivity_lists() {
    let v=run(&wrap("reg a @(posedge c); fsm s @(posedge c or posedge rst) begin statrst rst.force -> IDLE begin a.d=1'b0; end case IDLE ('b0) begin a.d=x; end default : IDLE; endfsm")).verilog;
    assert_eq!(v.matches("case (s_cur)").count(), 2);
    assert!(v.contains("always @(posedge c or posedge rst)") && v.contains("always @(posedge c)"));
}
#[test]
fn no_nested_selections() {
    for expr in [
        "x?x:x?x:x",
        "x?(x?x:x):x",
        "(x?x:x)?x:x",
        "x?~(x?x:x):x",
        "x?{1{x?x:x}}:x",
    ] {
        reject(&wrap(&format!("wire a={expr};")), "NESTED_TERNARY");
    }
    run(&wrap("wire a=(x?x:x) & (x?x:x);"));
    let o = run(&wrap("wire a=x?x:x; wire d=x?a:x; wire b1=x?d:x;"));
    assert!(o.warnings.iter().any(|w| w.contains("a -> d -> b1")));
}
#[test]
fn array_writes() {
    let src=wrap("reg [7:0] a {4} @(posedge c); if(x) begin a.d[0][3:0]=4'd0; a.d[0][7:4]=4'd1; a.d[1][7:0]=8'd2; end else a.d[:][7:0]=8'd3;");
    run(&src);
    reject(&src.replace("[7:4]", "[6:3]"), "MULTIDRIVER");
    reject(&src.replace("[1]", "[2'd0]"), "MULTIDRIVER");
    reject(&src.replace("[1]", "[:]"), "MULTIDRIVER");
    reject(&src.replace("[1]", "[{x,x}]"), "MULTIDRIVER");
    reject(&src.replace("[1]", "[4]"), "ARRAY_INDEX");
    reject(&src.replace("[:][7:0]", "[:][2:0]"), "ARRAY_BROADCAST");
    reject(&src.replace("8'd3", "{8{x}}"), "ARRAY_BROADCAST");
    reject(&src.replace("{4}", "{4}{2}"), "ARRAY_DIMENSION");
    reject(&src.replace("{4}", "[0:3]"), "ARRAY_DECL");
    reject(&src.replace("{4}", "{3}"), "ARRAY_DEPTH");
    reject(&SRC.replace(".q[addr]", ".q[:]"), "ARRAY_SELECTOR");
    for wrong in ["[*]", "[]", "[1:]", "[?]"] {
        let bad = src.replace("[:]", wrong);
        let e = compile(&bad, &Options::default()).unwrap_err();
        let t = e.render("x", &bad);
        assert!(
            t.contains("[:]") && t.matches("= help:").count() <= 3,
            "{t}"
        );
    }
}
#[test]
fn rhs_operators() {
    let v=run(&wrap("localparam [7:0] N = -8'd1; localparam [7:0] T={4{2'b10}}; localparam [0:0] A=&N; wire b0=^~T; wire b1 = |{N,x};")).verilog;
    assert!(v.contains("8'd255") && v.contains("8'd170") && v.contains("A = 1'd1"));
    reject(&wrap("wire a=|{x,y};"), "CDC");
    reject(&wrap("wire a=|rst;"), "RAW_RESET");
    reject(&wrap("wire a=|c;"), "CLOCK_OP");
    reject(&wrap("wire a={0{x}};"), "REPEAT_WIDTH");
    reject(&wrap("wire a={1025{x}};"), "REPEAT_WIDTH");
    for m in ["sext", "zext"] {
        reject(&wrap(&format!("wire a=x.{m}(4);")), "EXTENSION")
    }
}
