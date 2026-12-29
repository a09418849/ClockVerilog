`default_nettype none
module groups(
    input wire src,
    input wire clk,
    input wire en,
    input wire [1:0] d,
    output reg x,
    output reg y
);
    (* ASYNC_REG = "TRUE" *) reg en_sync_1_east;
    (* ASYNC_REG = "TRUE" *) reg en_sync_2_east;
    (* ASYNC_REG = "TRUE" *) reg en_sync_3_east;
    (* ASYNC_REG = "TRUE" *) reg en_sync_1_west;
    (* ASYNC_REG = "TRUE" *) reg en_sync_2_west;
    (* ASYNC_REG = "TRUE" *) reg en_sync_3_west;
    always @(posedge clk) begin
        if (en_sync_3_east) begin
            x <= d[0];
        end
    end
    always @(posedge clk) begin
        if (en_sync_3_west) begin
            y <= d[1];
        end
    end
    always @(posedge clk) begin
        en_sync_1_east <= en;
        en_sync_2_east <= en_sync_1_east;
        en_sync_3_east <= en_sync_2_east;
    end
    always @(posedge clk) begin
        en_sync_1_west <= en;
        en_sync_2_west <= en_sync_1_west;
        en_sync_3_west <= en_sync_2_west;
    end
endmodule

`default_nettype wire
