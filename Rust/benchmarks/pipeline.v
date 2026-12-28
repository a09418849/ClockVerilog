// Independent hand-written reference. Products and offset share the first stage.
module pipeline(
    input wire clk,
    input wire [31:0] a, c, d, offset,
    output reg [31:0] y1, y2
);
    reg [31:0] ad, cd, offset1, partial, offset2;
    always @(posedge clk) begin
        ad <= a * d;
        cd <= c * d;
        offset1 <= offset;
        partial <= ad + cd;
        offset2 <= offset1;
        y1 <= ad + cd + offset1;
        y2 <= partial + offset2;
    end
endmodule
