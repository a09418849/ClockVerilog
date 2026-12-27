`default_nettype none
module reset_logic(
    input wire clk,
    input wire reset_a,
    input wire reset_b,
    input wire en,
    output reg [7:0] count
);
    wire rst;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    
    assign rst = (reset_a | reset_b);
    
    always @(posedge clk) begin
        if (rst_sync_3) begin
            count <= 8'd0;
        end else begin
            if (en) begin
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
