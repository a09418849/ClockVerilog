`default_nettype none
module controls(
    input wire clk,
    input wire rst_n,
    input wire we,
    input wire [1:0] addr,
    input wire [7:0] data,
    output wire [7:0] value,
    output wire [5:0] flags,
    output wire [15:0] extended,
    output wire active,
    output reg sampled
);
    reg [7:0] rf_q_word_0;
    reg [7:0] rf_q_word_1;
    reg [7:0] rf_q_word_2;
    reg [7:0] rf_q_word_3;
    localparam __cv_state_4_mode_IDLE = 1'b0;
    localparam __cv_state_4_mode_RUN = 1'b1;
    (* fsm_encoding = "none" *) reg mode_cur;
    assign value = (((addr & 2'd2) != 2'd0) ? (((addr & 2'd1) != 2'd0) ? rf_q_word_3[7:0] : rf_q_word_2[7:0]) : (((addr &
        2'd1) != 2'd0) ? rf_q_word_1[7:0] : rf_q_word_0[7:0]));
    assign flags = {(|value), (&value), (^value), (~|value), (~&value), (~^value)};
    assign extended = {{8{value[7]}}, value};
    assign active = (mode_cur == __cv_state_4_mode_RUN);
    always @(posedge clk) begin
        if (!rst_n) begin
            rf_q_word_0[7:0] <= 8'd0;
            rf_q_word_1[7:0] <= 8'd0;
            rf_q_word_2[7:0] <= 8'd0;
            rf_q_word_3[7:0] <= 8'd0;
        end else begin
            if (we) begin
                if (addr == 2'd0) rf_q_word_0[7:0] <= data;
                if (addr == 2'd1) rf_q_word_1[7:0] <= data;
                if (addr == 2'd2) rf_q_word_2[7:0] <= data;
                if (addr == 2'd3) rf_q_word_3[7:0] <= data;
            end
        end
    end
    always @(posedge clk) begin
        if (!rst_n) begin
            sampled <= 1'b0;
        end else begin
            sampled <= 1'b1;
        end
    end
    always @(posedge clk or negedge rst_n) begin
        if (!rst_n) begin
            mode_cur <= __cv_state_4_mode_IDLE;
        end else begin
            case (mode_cur)
                __cv_state_4_mode_IDLE: begin
                    if (we) begin
                        mode_cur <= __cv_state_4_mode_RUN;
                    end
                end
                __cv_state_4_mode_RUN: begin
                    if ((!we)) begin
                        mode_cur <= __cv_state_4_mode_IDLE;
                    end
                end
                default: begin
                    mode_cur <= __cv_state_4_mode_IDLE;
                end
            endcase
        end
    end
endmodule

`default_nettype wire
