`timescale 1ns/1ps
module tb_verilog_bridge;
    reg clk = 0;
    reg other_clk = 0;
    reg [7:0] source_data = 0;
    wire [7:0] observed;
    reg [7:0] previous;
    reg [7:0] expected;
    integer sample;

    always #5 clk = ~clk;
    always #7 other_clk = ~other_clk;

    verilog_bridge dut (
        .clk(clk), .other_clk(other_clk), .source_data(source_data),
        .other_data(8'h00), .observed(observed)
    );

    initial begin
        @(posedge clk);
        #1;
        for (sample = 0; sample < 256; sample = sample + 1) begin
            previous = source_data;
            source_data = sample + 1;
            @(posedge clk);
            #1;
            expected = previous ^ 8'h3c;
            if (observed !== expected) begin
                $display("FAIL sample %0d expected %02x got %02x", sample, expected, observed);
                $fatal(1);
            end
        end
        $display("PASS 256 Verilog IP samples");
        $finish;
    end

    initial begin
        #3000;
        $fatal(1, "testbench timeout");
    end
endmodule
