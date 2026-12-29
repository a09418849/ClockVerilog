`timescale 1fs/1fs
module tb_hd;
reg p=0,v=0,l=0,r=0,rst=1,hpd=0;
always #10000000 p=!p;
always #13468032 v=!v;
always #3086424 l=!l;
always #13000000 r=!r;
wire run,failed,txerr,locked,fault,overflow,valid,sof,eol,msa,overrun;
wire [9:0] lane0,lane1;
wire [23:0] a,b,mvid,nvid;
wire [15:0] width,height;
dp_demo dut(p,v,l,r,rst,hpd,1'b1,run,failed,txerr,overrun,lane0,lane1,valid,
            a,b,sof,eol,mvid,nvid,width,height,msa,locked,fault,overflow);
wire [23:0] x=dut.x, y=dut.y;
wire de=dut.de, first=dut.first, last=dut.last;
integer sent=0,got=0,stalls=0,lines=0,headers=0;
reg prev=0;
// Measure video pixel ticks in one Nvid window independently of the MSA bytes.
integer pixel_ticks=0,start_count,measured;
always @(posedge v) pixel_ticks=pixel_ticks+2;
initial begin
    wait(msa===1); @(negedge l); start_count=pixel_ticks;
    repeat(32768) @(negedge l);
    measured=pixel_ticks-start_count;
    if(measured<15018 || measured>15020 || nvid!=32768 || mvid!=15019)
        $fatal(1,"measured pixel ticks %d",measured);
    $display("PASS measured %0d pixels / 32768 link symbols",measured);
end
function automatic [23:0] golden(input integer i);
    integer row;
    reg [2:0] color;
    begin
        row=25+(i/640)%720;
        color=3'(7-((i%640)/80));
        golden={{8{color[1]}},{8{color[2]}},{8{color[0]}}} ^ {16'd0,row[7:0]} ^ 24'(i/460800);
    end
endfunction
always @(posedge v) if(!rst && de) begin
    if(overrun) stalls=stalls+1;
    else begin
        if(x!==golden(sent) || y!==(golden(sent)^1) || first!==(sent%460800==0) || last!==(sent%640==639))
            $fatal(1,"bars %d %x %x",sent,x,golden(sent));
        sent=sent+1;
    end
end
always @(posedge l) if(!rst) begin
    if(failed || (run && txerr) || fault || overflow)
        $fatal(1,"link sent=%d got=%d policy=%b tx=%b rx=%b of=%b slot=%d unit=%d",sent,got,failed,txerr,fault,overflow,dut.tx.source.slot,dut.tx.source.unit);
    if(msa && !prev) begin
        if({mvid,nvid,width,height}!=={24'd15019,24'd32768,16'd1280,16'd720}) $fatal(1,"MSA %d/%d %dx%d",mvid,nvid,width,height);
        headers=headers+1;
    end
    prev<=msa;
end
always @(posedge r) if(!rst && valid) begin
    if(got>=sent || a!==golden(got) || b!==(golden(got)^1) || sof!==(got%460800==0) || eol!==(got%640==639))
        $fatal(1,"pair %d sent %d actual %h expected %h sof=%b eol=%b",got,sent,a,golden(got),sof,eol);
    if(eol) lines=lines+1;
    got=got+1;
end
initial begin
    repeat(20) @(negedge p);rst=0;repeat(5) @(negedge p);hpd=1;
    wait(got==921600);
    repeat(150) @(negedge l);
    if(stalls!=0 || sent!=got || lines!=1440 || headers!=2 || !dut.rx.empty || !dut.tx.source.empty) $fatal(1,"totals");
    $display("PASS 720p 2 frames, %0d pixels, %0d lines, %0d headers, %0d source stalls",2*got,lines,headers,stalls);
    $finish;
end
initial begin
    repeat(42000) #1000000000;
    $fatal(1,"timeout sent=%d got=%d",sent,got);
end
endmodule
