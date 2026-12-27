`default_nettype none
module deliberate_latch(
    input wire clk,
    input wire sel,
    input wire [7:0] data,
    output reg [7:0] a
);
    reg [7:0] y_latch_q;
    
    
    always @* begin
        if (sel) y_latch_q = data;
    end
    always @(posedge clk) begin
        a <= y_latch_q;
    end
endmodule
`default_nettype wire
