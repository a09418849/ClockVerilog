`default_nettype none
module clock_gate(
    input wire clk,
    input wire remote_clk,
    input wire enable,
    input wire remote_enable,
    output reg a,
    output reg b
);
    wire clk_gt_enable;
    reg clk_gt_enable_enable_latched;
    wire clk_gt_remote_enable_sync;
    reg clk_gt_remote_enable_sync_enable_latched;
    (* ASYNC_REG = "TRUE" *) reg remote_enable_sync_1;
    (* ASYNC_REG = "TRUE" *) reg remote_enable_sync_2;
    (* ASYNC_REG = "TRUE" *) reg remote_enable_sync_3;
    
    assign clk_gt_enable = clk & clk_gt_enable_enable_latched;
    assign clk_gt_remote_enable_sync = clk & clk_gt_remote_enable_sync_enable_latched;
    
    always @* begin
        if (!clk) clk_gt_enable_enable_latched = enable;
    end
    always @* begin
        if (!clk) clk_gt_remote_enable_sync_enable_latched = remote_enable_sync_3;
    end
    always @(posedge clk_gt_enable) begin
        a <= (!a);
    end
    always @(posedge clk_gt_remote_enable_sync) begin
        b <= (!b);
    end
    always @(posedge clk) begin
        remote_enable_sync_1 <= remote_enable;
        remote_enable_sync_2 <= remote_enable_sync_1;
        remote_enable_sync_3 <= remote_enable_sync_2;
    end
endmodule
`default_nettype wire
