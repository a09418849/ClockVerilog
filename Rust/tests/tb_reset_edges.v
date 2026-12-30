`timescale 1ns/1ps
module tb_reset_edges;
    reg clk = 0, rst = 0, rst_n = 1, en = 1, din = 0;
    wire synchronous, asynchronous, falling;
    reset_modes dut(.*);

    task tick;
        begin #3; clk=1; #3; clk=0; #3; end
    endtask
    task expect_outputs(input [1:0] expected);
        begin
            if ({synchronous, asynchronous} !== expected)
                $fatal(1, "expected %b, got %b%b", expected, synchronous, asynchronous);
        end
    endtask
    initial begin
        // Fill the synchronizer with zeroes and set both observed registers.
        repeat (6) tick;
        expect_outputs(2'b11);
        rst=1; #5; rst=0; #5;
        expect_outputs(2'b11);
        repeat (6) tick;
        expect_outputs(2'b11);

        // With rst held high, the third edge changes the final synchronizer Q.
        rst=1;
        repeat (2) begin tick; expect_outputs(2'b11); end
        tick; expect_outputs(2'b10);
        tick; expect_outputs(2'b00);

        // en stays high. Both registers can take new data on the fourth edge.
        rst=0;
        repeat (3) begin tick; expect_outputs(2'b00); end
        tick; expect_outputs(2'b11);
        $display("PASS reset_edges stopped pulse, assertion and release");
        $finish;
    end
endmodule
