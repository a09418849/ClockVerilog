`default_nettype none
module reset_modes(
    input wire clk,
    input wire rst,
    input wire rst_n,
    input wire en,
    input wire din,
    output reg synchronous,
    output reg asynchronous,
    output reg falling
);
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rst_n_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_n_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_n_sync_3;
    
    
    always @(posedge clk or posedge rst_sync_3) begin
        if (rst_sync_3) begin
            asynchronous <= 1'b0;
        end else begin
            if (en) begin
                asynchronous <= 1'b1;
            end
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            synchronous <= 1'b0;
        end else begin
            if (en) begin
                synchronous <= 1'b1;
            end
        end
    end
    always @(negedge clk or negedge rst_n_sync_3) begin
        if (!rst_n_sync_3) begin
            falling <= 1'b0;
        end else begin
            falling <= din;
        end
    end
    always @(posedge clk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
    always @(negedge clk) begin
        rst_n_sync_1 <= rst_n;
        rst_n_sync_2 <= rst_n_sync_1;
        rst_n_sync_3 <= rst_n_sync_2;
    end
endmodule
`default_nettype wire
