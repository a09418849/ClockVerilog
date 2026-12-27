`default_nettype none
module sync_demo(
    input wire src_clk,
    input wire clk_a,
    input wire clk_b,
    input wire level,
    input wire [7:0] data,
    input wire flag,
    output reg [7:0] a,
    output reg b,
    output wire combined
);
    reg remote;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_a_1;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_a_2;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_a_3;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_b_1;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_b_2;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_b_3;
    (* ASYNC_REG = "TRUE" *) reg remote_q_sync_posedge_clk_b_4;
    (* ASYNC_REG = "TRUE" *) reg flag_sync_1;
    (* ASYNC_REG = "TRUE" *) reg flag_sync_2;
    (* ASYNC_REG = "TRUE" *) reg flag_sync_3;
    
    assign combined = (remote_q_sync_posedge_clk_a_3 & flag_sync_3);
    
    always @(posedge src_clk) begin
        remote <= level;
    end
    always @(posedge clk_a) begin
        a <= (data + remote_q_sync_posedge_clk_a_3);
    end
    always @(posedge clk_b) begin
        b <= (flag & remote_q_sync_posedge_clk_b_4);
    end
    always @(posedge clk_a) begin
        remote_q_sync_posedge_clk_a_1 <= remote;
        remote_q_sync_posedge_clk_a_2 <= remote_q_sync_posedge_clk_a_1;
        remote_q_sync_posedge_clk_a_3 <= remote_q_sync_posedge_clk_a_2;
    end
    always @(posedge clk_b) begin
        remote_q_sync_posedge_clk_b_1 <= remote;
        remote_q_sync_posedge_clk_b_2 <= remote_q_sync_posedge_clk_b_1;
        remote_q_sync_posedge_clk_b_3 <= remote_q_sync_posedge_clk_b_2;
        remote_q_sync_posedge_clk_b_4 <= remote_q_sync_posedge_clk_b_3;
    end
    always @(posedge clk_a) begin
        flag_sync_1 <= flag;
        flag_sync_2 <= flag_sync_1;
        flag_sync_3 <= flag_sync_2;
    end
endmodule
`default_nettype wire
