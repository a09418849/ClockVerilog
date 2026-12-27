// A toy Verilog IP implementation solely for elaboration testing.
module clock_source(input wire source, input wire rst,
                    output wire generated_clk, output wire reset_out,
                    output wire status);
    assign generated_clk = source;
    assign reset_out = rst;
    assign status = 1'b1;
endmodule
