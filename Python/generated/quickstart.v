`default_nettype none
module counter(
    input wire clk,
    input wire rst,
    input wire enable,
    output reg [7:0] count
);
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    
    
    always @(posedge clk) begin
        if (rst_sync_3) begin
            count <= 8'd0;
        end else begin
            if (enable) begin
                count <= (count + 8'd1);
            end
        end
    end
    always @(posedge clk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
endmodule
`default_nettype wire
