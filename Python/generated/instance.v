`default_nettype none
module child(
    input wire clk,
    input wire [15:0] a,
    input wire [15:0] b,
    output reg [15:0] result
);
    
    
    always @(posedge clk) begin
        result <= (a + b);
    end
endmodule

module instance_example(
    input wire clka,
    input wire clkb,
    input wire flag,
    input wire [15:0] data,
    output wire [15:0] result
);
    (* ASYNC_REG = "TRUE" *) reg flag_sync_1;
    (* ASYNC_REG = "TRUE" *) reg flag_sync_2;
    (* ASYNC_REG = "TRUE" *) reg flag_sync_3;
    
    
    child u_alu (.clk(clkb), .a((data + flag_sync_3)), .b(16'd1), .result(result));
    always @(posedge clkb) begin
        flag_sync_1 <= flag;
        flag_sync_2 <= flag_sync_1;
        flag_sync_3 <= flag_sync_2;
    end
endmodule
`default_nettype wire
