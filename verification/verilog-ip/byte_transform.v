module byte_transform(
    input wire ip_clk,
    input wire [7:0] operand,
    output reg [7:0] result
);
    always @(posedge ip_clk) begin
        result <= operand ^ 8'h3c;
    end
endmodule
