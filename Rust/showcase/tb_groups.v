`timescale 1ns/1ps
module tb_groups;
    reg clk, rst;
    reg [63:0] a, b;
    wire [63:0] x, y;
    top unit(clk, rst, a, b, x, y);
    integer i, seed;
    reg [2:0] history;
    initial begin
        seed = 152;
        clk = 0;
        for (i = 0; i < 512; i = i+1) begin
            rst = i < 5 || (i % 23 == 0);
            a = {$random(seed), $random(seed)};
            b = ~a;
            #5 clk = 1;
            #2;
            if (i >= 3 && (x !== (history[2] ? 64'd0 : a) ||
                             y !== (history[2] ? 64'd0 : b)))
                $fatal(1, "group mismatch cycle %d", i);
            history = {history[1:0],rst};
            #3 clk = 0;
        end
        $display("PASS grouped controls");
    end
endmodule
