`timescale 1ns/1ps
module tb_guard;
    reg clk=0, rst=1, enable=1;
    reg [63:0] a=0, b=0;
    wire [63:0] sum, reference;
    wire valid, ready_ref;
    guard dut(clk,rst,enable,a,b,sum,valid);
    baseline ref_dut(clk,rst,enable,a,b,reference,ready_ref);
    integer i;
    always #5 clk = !clk;
    initial begin
        repeat (6) @(negedge clk);
        for(i=0;i<4096;i=i+1) begin
            rst=(i%73)<3;
            enable=$random;
            a={$random,$random};
            b={$random,$random};
            @(negedge clk);
            if ((valid!==ready_ref) || (sum!==reference)) $fatal(1,"mismatch at cycle %d",i);
        end
        $display("PASS 4096 FSM guard cycles");
        $finish;
    end
endmodule
