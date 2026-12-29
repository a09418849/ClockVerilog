use clockverilog::{compile, Options};

#[test]
fn sync_visibility() {
    for (expr, pass) in [
        ("{en.sync(3)}", false),
        ("{{(en.sync(3))}}", false),
        ("{1{en.sync(3)}}", false),
        ("{N{en.sync(3)}}", false),
        ("{en.sync(3).group(\"gp\")}", false),
        ("{8'b0,en.sync(3)}", true),
        ("{2{en.sync(3)}}", true),
    ] {
        let src=format!("module m(inclk a; inclk clk; input en @(posedge a); output mask;); localparam N=1; wire [8:0] mask @(posedge clk) = {expr}; endmodule");
        let r = compile(&src, &Options::default());
        if pass {
            assert!(r.is_ok(), "{r:?}")
        } else {
            assert_eq!(r.unwrap_err().code, "SYNC_ALIAS", "{expr}")
        }
    }
    for kw in ["enum", "struct", "typedef"] {
        assert_eq!(
            compile(
                &format!("module m(inclk c;); {kw} X; endmodule"),
                &Options::default()
            )
            .unwrap_err()
            .code,
            "EXPLICIT_STORAGE"
        );
    }
}
#[test]
fn bank_selectors() {
    let src="module m(inclk a; inclk c; input en @(posedge a); input we @(posedge c); input [3:0] wa @(posedge c); input [2:0] ra @(posedge c); input [7:0] d @(posedge c); output y;);
    reg [7:0] mem {16} @(posedge c);
    if(we) mem.d[wa][7:0]=d;
    wire [7:0] y=mem.q[{ra,en.sync(3)}][7:0]; endmodule";
    let w = compile(src, &Options::default())
        .unwrap()
        .warnings
        .join("\n");
    assert!(w.contains("W_FANOUT") && w.contains("64") && w.contains("sync-Q"));
    let o = compile(
        src,
        &Options {
            auto_buffer: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(o.metadata.syncs.len(), 1);
    assert!(o.verilog.contains("buf cvbuf_"));
}
#[test]
fn word_ownership() {
    let src="module m(inclk c; input a @(posedge c); input b @(posedge c); input [1:0] i @(posedge c); output y;);
    reg [7:0] mem {4} @(posedge c);
    if(a) mem.d[0][7:0]=8'd1;
    if(b) mem.d[1][7:0]=8'd2;
    wire [7:0] y=mem.q[i][7:0]; endmodule";
    compile(src, &Options::default()).unwrap();
    for index in ["0", "i", ":"] {
        let e = compile(
            &src.replace("d[1]", &format!("d[{index}]")),
            &Options::default(),
        )
        .unwrap_err();
        assert_eq!(e.code, "MULTIDRIVER");
        assert!(e.related.is_some())
    }
}
#[test]
fn identical_lanes() {
    let src = "module m(inclk c; input s @(posedge c); input [31:0] x @(posedge c); output y;);
    wire [32:0] y = s ? {x[31], x} : {1'b0, x}; endmodule";
    assert!(compile(src, &Options::default())
        .unwrap()
        .warnings
        .is_empty());
    assert!(
        compile(&src.replace("1'b0, x", "1'b0, ~x"), &Options::default())
            .unwrap()
            .warnings
            .iter()
            .any(|w| w.contains("W_FANOUT"))
    );
}
#[test]
fn table() {
    let src = "module m(inclk c; input [1:0] i @(posedge c); output y;);
    localparam [2:0] tab {4} = {3'd1,3'd5,3'd3,3'd7};
    wire [2:0] y = tab[i][2:0]; endmodule";
    let o = compile(src, &Options::default()).unwrap();
    assert!(o.verilog.contains("2'd0: tab = 3'd7;"));
    for (from, to, code) in [
        ("3'd7", "4'd7", "TABLE_WIDTH"),
        ("3'd1,", "", "TABLE_INIT"),
        ("tab[i][2:0]", "tab", "TABLE_INDEX"),
        ("tab[i]", "tab[i[0]]", "ARRAY_INDEX"),
    ] {
        assert_eq!(
            compile(&src.replace(from, to), &Options::default())
                .unwrap_err()
                .code,
            code
        )
    }
}

#[test]
fn specialize() {
    let src = "module leaf(inclk c; input [W-1:0] x @(posedge c); output y;);
      parameter W=8; localparam L=1; wire [W-1:0] y=x; endmodule
      module top(inclk c; input [2:0] a @(posedge c); output y; output z;);
      localparam N=2;
      leaf #(.W(N+1)) a0(.c(c),.x(a),.y(wire [2:0] y));
      leaf #(.W(3)) a1(.c(c),.x(a),.y(wire [2:0] z)); endmodule";
    let o = compile(src, &Options::default()).unwrap();
    assert_eq!(o.verilog.matches("module leaf").count(), 1);
    assert!(o.verilog.contains("localparam [31:0] W = 32'd3;"));
    for expr in [".L(3)", ".W(a)", ".X(3)", ".W(3),.W(4)", ".W(2)"] {
        assert!(
            compile(&src.replace(".W(3)", expr), &Options::default()).is_err(),
            "{expr}"
        )
    }
    let cycle = "module leaf(inclk c;); parameter N=0; leaf #(.N(N+1)) u(.c(c)); endmodule";
    assert_eq!(
        compile(cycle, &Options::default()).unwrap_err().code,
        "INSTANCE_CYCLE"
    );
}
#[test]
fn transparent_sync_and_real_packing() {
    let src =
        "module m(inclk a; inclk c; input en @(posedge a); input [63:0] x @(posedge c); output y;);
    wire mask @(posedge c) = en.sync(3) | 1'b0;
    wire [63:0] y=mask ? x : 64'd0; endmodule";
    for expr in [
        "en.sync(3) | 1'b0",
        "1'b1 & en.sync(3)",
        "(en.sync(3) ^ 1'b0)",
        "{8'b0,en.sync(3)}",
    ] {
        let w = compile(&src.replace("en.sync(3) | 1'b0", expr), &Options::default())
            .unwrap()
            .warnings
            .join("\n");
        assert!(
            w.contains("W_FANOUT") && w.contains("sync-Q"),
            "{expr}: {w}"
        )
    }
    let small = src.replace("[63:0]", "[7:0]").replace("64'd0", "8'd0");
    let o = compile(&small, &Options::default()).unwrap();
    assert!(o.warnings.iter().any(|w| w.contains("W_SYNC_TRANSPARENT")));
    let p = compile(
        &small.replace("en.sync(3) | 1'b0", "{8'b0,en.sync(3)}"),
        &Options::default(),
    )
    .unwrap();
    assert!(p.warnings.iter().any(|w| w.contains("W_TRUNCATE")));
}

#[test]
fn table_has_no_q_and_keeps_address_domain() {
    let src = "module t(inclk a; inclk b; input i @(posedge a); output v;);
        localparam [1:0] rom {2}={2'd2,2'd1};
        wire [1:0] v @(posedge b) = rom[i]; endmodule";
    assert!(compile(src, &Options::default()).is_err());
    let local = src.replace("posedge b", "posedge a");
    compile(&local, &Options::default()).unwrap();
    assert_eq!(
        compile(
            &local.replace("rom[i]", "rom.q[i][1:0]"),
            &Options::default()
        )
        .unwrap_err()
        .code,
        "PIN_DIRECTION"
    );
    let bad = local.replace("rom[i]", "rom[:]");
    assert!(compile(&bad, &Options::default()).is_err());
}
#[test]
fn displayport_top_design() {
    let mut files: Vec<_> = std::fs::read_dir("displayport")
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "cv"))
        .collect();
    files.sort();
    let source = files
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    let out = compile(
        &source,
        &Options {
            auto_buffer: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(out.verilog.contains("module dp_demo("));
    assert!(out.metadata.loads.iter().all(|l| l.count <= 32));
    assert!(!out.warnings.iter().any(|s| s.contains("W_TRUNCATE")));
}
