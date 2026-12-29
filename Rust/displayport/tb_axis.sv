module tb_axis;
reg clk=0,rst=1,ready=0,have=0;
always #5 clk=!clk;
wire take,valid,first,last;
wire [47:0] data;
reg [47:0] din;
reg sof=0,eol=0;
dp_axis_rx sink(clk,rst,din[23:0],din[47:24],sof,eol,have,ready,take,data,first,last,valid);
wire tready,transmit,bad;
wire [23:0] even,odd;
reg inject=0;
dp_axis_tx source(clk,rst,data,first^inject,last,valid,ready,tready,transmit,even,odd,bad);
integer sent=0,got=0,stalls=0,cycles=0;
reg stalled=0;
reg [49:0] previous;
always @(negedge clk) ready=($urandom%5>1);
always @(posedge clk) if (!rst) begin
    if(stalled && (valid!==1 || {first,last,data}!==previous)) $fatal(1,"unstable stalled beat");
    stalled=valid && !ready;
    if(stalled) stalls=stalls+1;
    previous={first,last,data};
    if(transmit && tready) begin
        if({odd,even}!=={~got[23:0],got[23:0]} || first!==(got==0) || last!==(got%640==639)) $fatal(1,"bad beat %d",got);
        got=got+1;
    end
    have<=0;
    if(take && sent<4096 && $urandom%7!=0) begin
        din<={~sent[23:0],sent[23:0]};
        sof<=(sent==0);
        eol<=(sent%640==639);
        have<=1;
        sent=sent+1;
    end
end
initial begin
    repeat(8) @(negedge clk);rst=0;
    wait(got>=4000);@(negedge clk);
    if(bad!==0 || stalls<100) $fatal;
    inject=1;wait(got==4096);@(negedge clk);
    if(!bad || sent!=got) $fatal;
    $display("PASS AXI Stream 4096 pairs, stalls and incorrect SOF");
    $finish;
end
initial #200000 $fatal;
endmodule
