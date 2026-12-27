`default_nettype none
module external_ip(
    input wire clk,
    input wire rst,
    output reg ready
);
    wire slow;
    wire child_rst;
    wire status;
    (* ASYNC_REG = "TRUE" *) reg child_rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg child_rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg child_rst_sync_3;
    
    
    clock_source u_source (.source(clk), .rst(rst), .generated_clk(slow), .reset_out(child_rst), .status(status));
    always @(posedge slow) begin
        if (child_rst_sync_3) begin
            ready <= 1'b0;
        end else begin
            ready <= status;
        end
    end
    always @(posedge slow) begin
        child_rst_sync_1 <= child_rst;
        child_rst_sync_2 <= child_rst_sync_1;
        child_rst_sync_3 <= child_rst_sync_2;
    end
endmodule
`default_nettype wire
