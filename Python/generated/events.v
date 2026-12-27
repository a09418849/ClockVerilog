`default_nettype none
module pulse_test(
    input wire clk,
    input wire rst,
    input wire src_rise,
    output reg out_rise,
    input wire src_fall,
    output reg out_fall,
    input wire src_repeat,
    output reg out_repeat,
    input wire src_once,
    output reg out_once,
    input wire src_fast,
    output reg out_fast,
    input wire src_bare,
    output reg out_bare
);
    localparam RUN_rise = 1'd0;
    (* fsm_encoding = "none" *) reg state_rise_cur;
    localparam RUN_fall = 1'd0;
    (* fsm_encoding = "none" *) reg state_fall_cur;
    localparam RUN_repeat = 1'd0;
    (* fsm_encoding = "none" *) reg state_repeat_cur;
    localparam RUN_once = 1'd0;
    (* fsm_encoding = "none" *) reg state_once_cur;
    localparam RUN_fast = 1'd0;
    (* fsm_encoding = "none" *) reg state_fast_cur;
    localparam RUN_bare = 1'd0;
    (* fsm_encoding = "none" *) reg state_bare_cur;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    reg [1:0] src_rise_rise_pulse_3_remaining;
    reg src_rise_rise_pulse_3_gap;
    reg src_rise_rise_pulse_3_pending;
    wire src_rise_rise_pulse_3_hit;
    wire src_rise_rise_pulse_3_fire;
    wire src_rise_rise_pulse_3;
    reg src_rise_rise_pulse_3_prev;
    reg src_rise_rise_pulse_3_valid;
    reg [1:0] src_fall_fall_pulse_3_remaining;
    reg src_fall_fall_pulse_3_gap;
    reg src_fall_fall_pulse_3_pending;
    wire src_fall_fall_pulse_3_hit;
    wire src_fall_fall_pulse_3_fire;
    wire src_fall_fall_pulse_3;
    reg src_fall_fall_pulse_3_prev;
    reg src_fall_fall_pulse_3_valid;
    reg [1:0] src_repeat_cnt_3_pulse_3_remaining;
    reg src_repeat_cnt_3_pulse_3_gap;
    reg src_repeat_cnt_3_pulse_3_pending;
    wire src_repeat_cnt_3_pulse_3_hit;
    wire src_repeat_cnt_3_pulse_3_fire;
    wire src_repeat_cnt_3_pulse_3;
    reg [1:0] src_repeat_cnt_3_pulse_3_count;
    reg [1:0] src_once_cnt_rst_3_pulse_3_remaining;
    reg src_once_cnt_rst_3_pulse_3_gap;
    reg src_once_cnt_rst_3_pulse_3_pending;
    wire src_once_cnt_rst_3_pulse_3_hit;
    wire src_once_cnt_rst_3_pulse_3_fire;
    wire src_once_cnt_rst_3_pulse_3;
    reg [1:0] src_once_cnt_rst_3_pulse_3_count;
    reg [1:0] src_fast_cnt_1_pulse_3_remaining;
    reg src_fast_cnt_1_pulse_3_gap;
    reg src_fast_cnt_1_pulse_3_pending;
    wire src_fast_cnt_1_pulse_3_hit;
    wire src_fast_cnt_1_pulse_3_fire;
    wire src_fast_cnt_1_pulse_3;
    reg src_fast_cnt_1_pulse_3_count;
    reg src_bare_cnt_5_pulse_1_remaining;
    reg src_bare_cnt_5_pulse_1_gap;
    reg src_bare_cnt_5_pulse_1_pending;
    wire src_bare_cnt_5_pulse_1_hit;
    wire src_bare_cnt_5_pulse_1_fire;
    wire src_bare_cnt_5_pulse_1;
    reg [2:0] src_bare_cnt_5_pulse_1_count;
    
    assign src_rise_rise_pulse_3_hit = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) && !src_rise_rise_pulse_3_pending && (src_rise_rise_pulse_3_valid && (src_rise & ~src_rise_rise_pulse_3_prev));
    assign src_rise_rise_pulse_3_fire = !(rst_sync_3) && (src_rise_rise_pulse_3_remaining == 2'd0) && !src_rise_rise_pulse_3_gap && (src_rise_rise_pulse_3_pending || src_rise_rise_pulse_3_hit);
    assign src_rise_rise_pulse_3 = !(rst_sync_3) && ((src_rise_rise_pulse_3_remaining != 2'd0) || src_rise_rise_pulse_3_fire);
    assign src_fall_fall_pulse_3_hit = !(rst_sync_3) && (src_fall_fall_pulse_3_remaining == 2'd0) && !src_fall_fall_pulse_3_pending && (src_fall_fall_pulse_3_valid && (~src_fall & src_fall_fall_pulse_3_prev));
    assign src_fall_fall_pulse_3_fire = !(rst_sync_3) && (src_fall_fall_pulse_3_remaining == 2'd0) && !src_fall_fall_pulse_3_gap && (src_fall_fall_pulse_3_pending || src_fall_fall_pulse_3_hit);
    assign src_fall_fall_pulse_3 = !(rst_sync_3) && ((src_fall_fall_pulse_3_remaining != 2'd0) || src_fall_fall_pulse_3_fire);
    assign src_repeat_cnt_3_pulse_3_hit = !(rst_sync_3) && (src_repeat_cnt_3_pulse_3_remaining == 2'd0) && !src_repeat_cnt_3_pulse_3_pending && ((src_repeat && (src_repeat_cnt_3_pulse_3_count == 2'd2)));
    assign src_repeat_cnt_3_pulse_3_fire = !(rst_sync_3) && (src_repeat_cnt_3_pulse_3_remaining == 2'd0) && !src_repeat_cnt_3_pulse_3_gap && (src_repeat_cnt_3_pulse_3_pending || src_repeat_cnt_3_pulse_3_hit);
    assign src_repeat_cnt_3_pulse_3 = !(rst_sync_3) && ((src_repeat_cnt_3_pulse_3_remaining != 2'd0) || src_repeat_cnt_3_pulse_3_fire);
    assign src_once_cnt_rst_3_pulse_3_hit = !(rst_sync_3) && (src_once_cnt_rst_3_pulse_3_remaining == 2'd0) && !src_once_cnt_rst_3_pulse_3_pending && ((src_once && (src_once_cnt_rst_3_pulse_3_count == 2'd2)));
    assign src_once_cnt_rst_3_pulse_3_fire = !(rst_sync_3) && (src_once_cnt_rst_3_pulse_3_remaining == 2'd0) && !src_once_cnt_rst_3_pulse_3_gap && (src_once_cnt_rst_3_pulse_3_pending || src_once_cnt_rst_3_pulse_3_hit);
    assign src_once_cnt_rst_3_pulse_3 = !(rst_sync_3) && ((src_once_cnt_rst_3_pulse_3_remaining != 2'd0) || src_once_cnt_rst_3_pulse_3_fire);
    assign src_fast_cnt_1_pulse_3_hit = !(rst_sync_3) && (src_fast_cnt_1_pulse_3_remaining == 2'd0) && !src_fast_cnt_1_pulse_3_pending && ((src_fast && (src_fast_cnt_1_pulse_3_count == 1'd0)));
    assign src_fast_cnt_1_pulse_3_fire = !(rst_sync_3) && (src_fast_cnt_1_pulse_3_remaining == 2'd0) && !src_fast_cnt_1_pulse_3_gap && (src_fast_cnt_1_pulse_3_pending || src_fast_cnt_1_pulse_3_hit);
    assign src_fast_cnt_1_pulse_3 = !(rst_sync_3) && ((src_fast_cnt_1_pulse_3_remaining != 2'd0) || src_fast_cnt_1_pulse_3_fire);
    assign src_bare_cnt_5_pulse_1_hit = !(rst_sync_3) && (src_bare_cnt_5_pulse_1_remaining == 1'd0) && !src_bare_cnt_5_pulse_1_pending && ((src_bare && (src_bare_cnt_5_pulse_1_count == 3'd4)));
    assign src_bare_cnt_5_pulse_1_fire = !(rst_sync_3) && (src_bare_cnt_5_pulse_1_remaining == 1'd0) && !src_bare_cnt_5_pulse_1_gap && (src_bare_cnt_5_pulse_1_pending || src_bare_cnt_5_pulse_1_hit);
    assign src_bare_cnt_5_pulse_1 = !(rst_sync_3) && ((src_bare_cnt_5_pulse_1_remaining != 1'd0) || src_bare_cnt_5_pulse_1_fire);
    
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_rise <= 1'b0;
        end else begin
            case (state_rise_cur)
                RUN_rise: begin
                    if (src_rise_rise_pulse_3) begin
                        out_rise <= 1'b1;
                    end else begin
                        out_rise <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_rise_cur <= RUN_rise;
        end else begin
            case (state_rise_cur)
                RUN_rise: begin
                    if (src_rise_rise_pulse_3) begin
                        state_rise_cur <= RUN_rise;
                    end else begin
                        state_rise_cur <= RUN_rise;
                    end
                end
                default: begin
                    state_rise_cur <= RUN_rise;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_fall <= 1'b0;
        end else begin
            case (state_fall_cur)
                RUN_fall: begin
                    if (src_fall_fall_pulse_3) begin
                        out_fall <= 1'b1;
                    end else begin
                        out_fall <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_fall_cur <= RUN_fall;
        end else begin
            case (state_fall_cur)
                RUN_fall: begin
                    if (src_fall_fall_pulse_3) begin
                        state_fall_cur <= RUN_fall;
                    end else begin
                        state_fall_cur <= RUN_fall;
                    end
                end
                default: begin
                    state_fall_cur <= RUN_fall;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_repeat <= 1'b0;
        end else begin
            case (state_repeat_cur)
                RUN_repeat: begin
                    if (src_repeat_cnt_3_pulse_3) begin
                        out_repeat <= 1'b1;
                    end else begin
                        out_repeat <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_repeat_cur <= RUN_repeat;
        end else begin
            case (state_repeat_cur)
                RUN_repeat: begin
                    if (src_repeat_cnt_3_pulse_3) begin
                        state_repeat_cur <= RUN_repeat;
                    end else begin
                        state_repeat_cur <= RUN_repeat;
                    end
                end
                default: begin
                    state_repeat_cur <= RUN_repeat;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_once <= 1'b0;
        end else begin
            case (state_once_cur)
                RUN_once: begin
                    if (src_once_cnt_rst_3_pulse_3) begin
                        out_once <= 1'b1;
                    end else begin
                        out_once <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_once_cur <= RUN_once;
        end else begin
            case (state_once_cur)
                RUN_once: begin
                    if (src_once_cnt_rst_3_pulse_3) begin
                        state_once_cur <= RUN_once;
                    end else begin
                        state_once_cur <= RUN_once;
                    end
                end
                default: begin
                    state_once_cur <= RUN_once;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_fast <= 1'b0;
        end else begin
            case (state_fast_cur)
                RUN_fast: begin
                    if (src_fast_cnt_1_pulse_3) begin
                        out_fast <= 1'b1;
                    end else begin
                        out_fast <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_fast_cur <= RUN_fast;
        end else begin
            case (state_fast_cur)
                RUN_fast: begin
                    if (src_fast_cnt_1_pulse_3) begin
                        state_fast_cur <= RUN_fast;
                    end else begin
                        state_fast_cur <= RUN_fast;
                    end
                end
                default: begin
                    state_fast_cur <= RUN_fast;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            out_bare <= 1'b0;
        end else begin
            case (state_bare_cur)
                RUN_bare: begin
                    if (src_bare_cnt_5_pulse_1) begin
                        out_bare <= 1'b1;
                    end else begin
                        out_bare <= 1'b0;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_bare_cur <= RUN_bare;
        end else begin
            case (state_bare_cur)
                RUN_bare: begin
                    if (src_bare_cnt_5_pulse_1) begin
                        state_bare_cur <= RUN_bare;
                    end else begin
                        state_bare_cur <= RUN_bare;
                    end
                end
                default: begin
                    state_bare_cur <= RUN_bare;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
    always @(posedge clk) begin
        src_rise_rise_pulse_3_prev <= src_rise;
        if (rst_sync_3) src_rise_rise_pulse_3_valid <= 1'b0; else src_rise_rise_pulse_3_valid <= 1'b1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_rise_rise_pulse_3_remaining <= 2'd0; src_rise_rise_pulse_3_gap <= 1'b0; src_rise_rise_pulse_3_pending <= 1'b0; end
        else if (src_rise_rise_pulse_3_remaining != 2'd0) begin
            src_rise_rise_pulse_3_remaining <= src_rise_rise_pulse_3_remaining - 2'd1;
            src_rise_rise_pulse_3_gap <= (src_rise_rise_pulse_3_remaining == 2'd1);
        end
        else if (src_rise_rise_pulse_3_gap) begin src_rise_rise_pulse_3_gap <= 1'b0; src_rise_rise_pulse_3_pending <= src_rise_rise_pulse_3_hit; end
        else if (src_rise_rise_pulse_3_fire) begin src_rise_rise_pulse_3_remaining <= 2'd2; src_rise_rise_pulse_3_gap <= 1'b0; src_rise_rise_pulse_3_pending <= 1'b0; end
    end
    always @(posedge clk) begin
        src_fall_fall_pulse_3_prev <= src_fall;
        if (rst_sync_3) src_fall_fall_pulse_3_valid <= 1'b0; else src_fall_fall_pulse_3_valid <= 1'b1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_fall_fall_pulse_3_remaining <= 2'd0; src_fall_fall_pulse_3_gap <= 1'b0; src_fall_fall_pulse_3_pending <= 1'b0; end
        else if (src_fall_fall_pulse_3_remaining != 2'd0) begin
            src_fall_fall_pulse_3_remaining <= src_fall_fall_pulse_3_remaining - 2'd1;
            src_fall_fall_pulse_3_gap <= (src_fall_fall_pulse_3_remaining == 2'd1);
        end
        else if (src_fall_fall_pulse_3_gap) begin src_fall_fall_pulse_3_gap <= 1'b0; src_fall_fall_pulse_3_pending <= src_fall_fall_pulse_3_hit; end
        else if (src_fall_fall_pulse_3_fire) begin src_fall_fall_pulse_3_remaining <= 2'd2; src_fall_fall_pulse_3_gap <= 1'b0; src_fall_fall_pulse_3_pending <= 1'b0; end
    end
    always @(posedge clk) begin
        if (rst_sync_3) src_repeat_cnt_3_pulse_3_count <= 2'd0;
        else if ((src_repeat_cnt_3_pulse_3_remaining != 2'd0) || src_repeat_cnt_3_pulse_3_pending) begin end
        else if (!src_repeat) src_repeat_cnt_3_pulse_3_count <= 2'd0;
        else if (src_repeat_cnt_3_pulse_3_hit) src_repeat_cnt_3_pulse_3_count <= 2'd0;
        else if (src_repeat_cnt_3_pulse_3_count < 2'd2) src_repeat_cnt_3_pulse_3_count <= src_repeat_cnt_3_pulse_3_count + 2'd1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_repeat_cnt_3_pulse_3_remaining <= 2'd0; src_repeat_cnt_3_pulse_3_gap <= 1'b0; src_repeat_cnt_3_pulse_3_pending <= 1'b0; end
        else if (src_repeat_cnt_3_pulse_3_remaining != 2'd0) begin
            src_repeat_cnt_3_pulse_3_remaining <= src_repeat_cnt_3_pulse_3_remaining - 2'd1;
            src_repeat_cnt_3_pulse_3_gap <= (src_repeat_cnt_3_pulse_3_remaining == 2'd1);
        end
        else if (src_repeat_cnt_3_pulse_3_gap) begin src_repeat_cnt_3_pulse_3_gap <= 1'b0; src_repeat_cnt_3_pulse_3_pending <= src_repeat_cnt_3_pulse_3_hit; end
        else if (src_repeat_cnt_3_pulse_3_fire) begin src_repeat_cnt_3_pulse_3_remaining <= 2'd2; src_repeat_cnt_3_pulse_3_gap <= 1'b0; src_repeat_cnt_3_pulse_3_pending <= 1'b0; end
    end
    always @(posedge clk) begin
        if (rst_sync_3) src_once_cnt_rst_3_pulse_3_count <= 2'd0;
        else if ((src_once_cnt_rst_3_pulse_3_remaining != 2'd0) || src_once_cnt_rst_3_pulse_3_pending) begin end
        else if (!src_once) src_once_cnt_rst_3_pulse_3_count <= 2'd0;
        else if (src_once_cnt_rst_3_pulse_3_hit) src_once_cnt_rst_3_pulse_3_count <= 2'd3;
        else if (src_once_cnt_rst_3_pulse_3_count < 2'd2) src_once_cnt_rst_3_pulse_3_count <= src_once_cnt_rst_3_pulse_3_count + 2'd1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_once_cnt_rst_3_pulse_3_remaining <= 2'd0; src_once_cnt_rst_3_pulse_3_gap <= 1'b0; src_once_cnt_rst_3_pulse_3_pending <= 1'b0; end
        else if (src_once_cnt_rst_3_pulse_3_remaining != 2'd0) begin
            src_once_cnt_rst_3_pulse_3_remaining <= src_once_cnt_rst_3_pulse_3_remaining - 2'd1;
            src_once_cnt_rst_3_pulse_3_gap <= (src_once_cnt_rst_3_pulse_3_remaining == 2'd1);
        end
        else if (src_once_cnt_rst_3_pulse_3_gap) begin src_once_cnt_rst_3_pulse_3_gap <= 1'b0; src_once_cnt_rst_3_pulse_3_pending <= src_once_cnt_rst_3_pulse_3_hit; end
        else if (src_once_cnt_rst_3_pulse_3_fire) begin src_once_cnt_rst_3_pulse_3_remaining <= 2'd2; src_once_cnt_rst_3_pulse_3_gap <= 1'b0; src_once_cnt_rst_3_pulse_3_pending <= 1'b0; end
    end
    always @(posedge clk) begin
        if (rst_sync_3) src_fast_cnt_1_pulse_3_count <= 1'd0;
        else if ((src_fast_cnt_1_pulse_3_remaining != 2'd0) || src_fast_cnt_1_pulse_3_pending) begin end
        else if (!src_fast) src_fast_cnt_1_pulse_3_count <= 1'd0;
        else if (src_fast_cnt_1_pulse_3_hit) src_fast_cnt_1_pulse_3_count <= 1'd0;
        else if (src_fast_cnt_1_pulse_3_count < 1'd0) src_fast_cnt_1_pulse_3_count <= src_fast_cnt_1_pulse_3_count + 1'd1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_fast_cnt_1_pulse_3_remaining <= 2'd0; src_fast_cnt_1_pulse_3_gap <= 1'b0; src_fast_cnt_1_pulse_3_pending <= 1'b0; end
        else if (src_fast_cnt_1_pulse_3_remaining != 2'd0) begin
            src_fast_cnt_1_pulse_3_remaining <= src_fast_cnt_1_pulse_3_remaining - 2'd1;
            src_fast_cnt_1_pulse_3_gap <= (src_fast_cnt_1_pulse_3_remaining == 2'd1);
        end
        else if (src_fast_cnt_1_pulse_3_gap) begin src_fast_cnt_1_pulse_3_gap <= 1'b0; src_fast_cnt_1_pulse_3_pending <= src_fast_cnt_1_pulse_3_hit; end
        else if (src_fast_cnt_1_pulse_3_fire) begin src_fast_cnt_1_pulse_3_remaining <= 2'd2; src_fast_cnt_1_pulse_3_gap <= 1'b0; src_fast_cnt_1_pulse_3_pending <= 1'b0; end
    end
    always @(posedge clk) begin
        if (rst_sync_3) src_bare_cnt_5_pulse_1_count <= 3'd0;
        else if ((src_bare_cnt_5_pulse_1_remaining != 1'd0) || src_bare_cnt_5_pulse_1_pending) begin end
        else if (!src_bare) src_bare_cnt_5_pulse_1_count <= 3'd0;
        else if (src_bare_cnt_5_pulse_1_hit) src_bare_cnt_5_pulse_1_count <= 3'd0;
        else if (src_bare_cnt_5_pulse_1_count < 3'd4) src_bare_cnt_5_pulse_1_count <= src_bare_cnt_5_pulse_1_count + 3'd1;
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin src_bare_cnt_5_pulse_1_remaining <= 1'd0; src_bare_cnt_5_pulse_1_gap <= 1'b0; src_bare_cnt_5_pulse_1_pending <= 1'b0; end
        else if (src_bare_cnt_5_pulse_1_remaining != 1'd0) begin
            src_bare_cnt_5_pulse_1_remaining <= src_bare_cnt_5_pulse_1_remaining - 1'd1;
            src_bare_cnt_5_pulse_1_gap <= (src_bare_cnt_5_pulse_1_remaining == 1'd1);
        end
        else if (src_bare_cnt_5_pulse_1_gap) begin src_bare_cnt_5_pulse_1_gap <= 1'b0; src_bare_cnt_5_pulse_1_pending <= src_bare_cnt_5_pulse_1_hit; end
        else if (src_bare_cnt_5_pulse_1_fire) begin src_bare_cnt_5_pulse_1_remaining <= 1'd0; src_bare_cnt_5_pulse_1_gap <= 1'b1; src_bare_cnt_5_pulse_1_pending <= 1'b0; end
    end
endmodule
`default_nettype wire
