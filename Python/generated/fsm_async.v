`default_nettype none
module fsm_async(
    input wire clk,
    input wire rst,
    input wire go,
    input wire done,
    output wire busy
);
    localparam IDLE = 1'd0;
    localparam WORK = 1'd1;
    (* fsm_encoding = "none" *) reg state_cur;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    
    assign busy = (state_cur == WORK);
    
    always @(posedge clk or posedge rst_sync_3) begin
        if (rst_sync_3) begin
            state_cur <= IDLE;
        end else begin
            case (state_cur)
                IDLE: begin
                    if (go) begin
                        state_cur <= WORK;
                    end
                end
                WORK: begin
                    if (done) begin
                        state_cur <= IDLE;
                    end
                end
                default: begin
                    state_cur <= 1'bx;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
endmodule
`default_nettype wire
