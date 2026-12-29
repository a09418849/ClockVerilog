`timescale 1ns/1ps
// Inject a late sample in one RTL chain to test connectivity, not metastability.
module tb_independent;
    reg clk, src, en;
    reg [1:0] d;
    wire x,y;
    groups dut(src,clk,en,d,x,y);
    task tick;
        begin
            #5 clk = 1;
            #1 clk = 0;
            #4;
        end
    endtask
    initial begin
        src=0; clk=0; en=1; d=0;
        repeat(4) tick;
        if ({y,x} !== 2'b00) $fatal(1,"initial capture");
        en=0;
        repeat(3) tick;
        en=1; d=3;
        force dut.en_sync_1_west = 1'b0;
        tick;
        release dut.en_sync_1_west;
        repeat(2) tick;
        if ({y,x} !== 2'b00) $fatal(1,"early capture");
        tick;
        if ({y,x} !== 2'b01) $fatal(1,"chains did not resolve independently");
        tick;
        if ({y,x} !== 2'b11) $fatal(1,"west did not capture");
        $display("PASS independent first-stage injection");
    end
endmodule
