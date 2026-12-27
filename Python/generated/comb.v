`default_nettype none
module comb(
    input wire clk,
    input wire [7:0] a,
    input wire [15:0] b,
    input wire sel,
    output wire [16:0] sum,
    output wire [23:0] packed_data,
    output wire [3:0] nibble,
    output wire eq
);
    
    assign sum = (sel ? (a + b) : b);
    assign packed_data = {a, b};
    assign nibble = b[3:0];
    assign eq = (a == b);
    
endmodule
`default_nettype wire
