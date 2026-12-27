`default_nettype none
module i2c_master(
    input wire clk,
    input wire rst,
    inout wire scl,
    inout wire sda,
    input wire req_valid,
    input wire [6:0] req_addr,
    input wire req_read,
    input wire [7:0] req_wdata,
    output wire req_ready,
    output wire busy,
    output reg [7:0] rx,
    output reg error,
    output reg done
);
    localparam [31:0] PHASE_CYCLES = 32'd500;
    localparam [31:0] DIV_WIDTH = 32'd9;
    localparam [8:0] DIV_LAST = 9'd499;
    localparam [8:0] DIV_ZERO = 9'd0;
    localparam [8:0] DIV_ONE = 9'd1;
    localparam [1:0] PH_ADDR = 2'd0;
    localparam [1:0] PH_TX = 2'd1;
    localparam [1:0] PH_RX = 2'd2;
    reg [8:0] div;
    reg scl_low;
    reg sda_low;
    reg read_req;
    reg [1:0] phase;
    reg [3:0] slot;
    reg [7:0] tx;
    reg [7:0] saved_wdata;
    wire tick;
    localparam [3:0] __cv_state_9_state_i2c_IDLE = 4'b0000;
    localparam [3:0] __cv_state_9_state_i2c_WAIT_FREE = 4'b0001;
    localparam [3:0] __cv_state_9_state_i2c_FREE_HOLD = 4'b0010;
    localparam [3:0] __cv_state_9_state_i2c_START_HOLD = 4'b0011;
    localparam [3:0] __cv_state_9_state_i2c_BIT_FALL = 4'b0100;
    localparam [3:0] __cv_state_9_state_i2c_BIT_SETUP = 4'b0101;
    localparam [3:0] __cv_state_9_state_i2c_BIT_RISE = 4'b0110;
    localparam [3:0] __cv_state_9_state_i2c_BIT_HIGH = 4'b0111;
    localparam [3:0] __cv_state_9_state_i2c_STOP_FALL = 4'b1000;
    localparam [3:0] __cv_state_9_state_i2c_STOP_SETUP = 4'b1001;
    localparam [3:0] __cv_state_9_state_i2c_STOP_RISE = 4'b1010;
    localparam [3:0] __cv_state_9_state_i2c_STOP_HIGH = 4'b1011;
    localparam [3:0] __cv_state_9_state_i2c_STOP_RELEASE = 4'b1100;
    localparam [3:0] __cv_state_9_state_i2c_RECOVER = 4'b1101;
    (* fsm_encoding = "none" *) reg [3:0] state_i2c_cur;
    wire accept;
    wire bus_free;
    wire sending;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    (* ASYNC_REG = "TRUE" *) reg scl_i_sync_1;
    (* ASYNC_REG = "TRUE" *) reg scl_i_sync_2;
    (* ASYNC_REG = "TRUE" *) reg scl_i_sync_3;
    (* ASYNC_REG = "TRUE" *) reg sda_i_sync_1;
    (* ASYNC_REG = "TRUE" *) reg sda_i_sync_2;
    (* ASYNC_REG = "TRUE" *) reg sda_i_sync_3;
    assign scl = (scl_low ? 1'b0 : 1'bz);
    assign sda = (sda_low ? 1'b0 : 1'bz);
    assign tick = (div == DIV_LAST);
    assign req_ready = (((state_i2c_cur == __cv_state_9_state_i2c_IDLE)) && (!rst_sync_3));
    assign accept = (req_valid && req_ready);
    assign busy = (state_i2c_cur != __cv_state_9_state_i2c_IDLE);
    assign bus_free = (scl_i_sync_3 && sda_i_sync_3);
    assign sending = (((phase != PH_RX)) && ((slot != 4'd8)));
    always @(posedge clk) begin
        div <= (((rst_sync_3 || tick)) ? DIV_ZERO : (div + DIV_ONE));
    end
    always @(posedge clk) begin
        done <= (((tick && ((state_i2c_cur == __cv_state_9_state_i2c_STOP_RELEASE))) && bus_free) && (!rst_sync_3));
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_i2c_cur <= __cv_state_9_state_i2c_IDLE;
            scl_low <= 1'b0;
            sda_low <= 1'b0;
            read_req <= 1'b0;
            phase <= PH_ADDR;
            slot <= 4'd0;
            tx <= 8'd0;
            saved_wdata <= 8'd0;
            rx <= 8'd0;
            error <= 1'b0;
        end else begin
            case (state_i2c_cur)
                __cv_state_9_state_i2c_IDLE: begin
                    if (accept) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_WAIT_FREE;
                        tx <= {req_addr, req_read};
                        rx <= 8'd0;
                        saved_wdata <= req_wdata;
                        read_req <= req_read;
                        phase <= PH_ADDR;
                        slot <= 4'd0;
                        error <= 1'b0;
                        scl_low <= 1'b0;
                        sda_low <= 1'b0;
                    end
                end
                __cv_state_9_state_i2c_WAIT_FREE: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_FREE_HOLD;
                    end
                end
                __cv_state_9_state_i2c_FREE_HOLD: begin
                    if ((!bus_free)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_WAIT_FREE;
                    end else begin
                        if (tick) begin
                            state_i2c_cur <= __cv_state_9_state_i2c_START_HOLD;
                            sda_low <= 1'b1;
                        end
                    end
                end
                __cv_state_9_state_i2c_START_HOLD: begin
                    if (tick) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_FALL;
                        scl_low <= 1'b1;
                    end
                end
                __cv_state_9_state_i2c_BIT_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_SETUP;
                        sda_low <= (sending ? (!tx[7]) : 1'b0);
                    end
                end
                __cv_state_9_state_i2c_BIT_SETUP: begin
                    if (tick) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_RISE;
                        scl_low <= 1'b0;
                    end
                end
                __cv_state_9_state_i2c_BIT_RISE: begin
                    if ((tick && scl_i_sync_3)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_HIGH;
                    end
                end
                __cv_state_9_state_i2c_BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_RISE;
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            state_i2c_cur <= __cv_state_9_state_i2c_BIT_FALL;
                            scl_low <= 1'b1;
                            slot <= (slot + 4'd1);
                            if ((phase == PH_RX)) begin
                                rx <= {rx[6:0], sda_i_sync_3};
                            end else begin
                                tx <= {tx[6:0], 1'b0};
                            end
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                                state_i2c_cur <= __cv_state_9_state_i2c_STOP_FALL;
                                scl_low <= 1'b1;
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                    state_i2c_cur <= __cv_state_9_state_i2c_STOP_FALL;
                                    scl_low <= 1'b1;
                                    error <= 1'b1;
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        state_i2c_cur <= __cv_state_9_state_i2c_BIT_FALL;
                                        scl_low <= 1'b1;
                                        slot <= 4'd0;
                                        if (read_req) begin
                                            phase <= PH_RX;
                                        end else begin
                                            phase <= PH_TX;
                                            tx <= saved_wdata;
                                        end
                                    end else begin
                                        if (tick) begin
                                            state_i2c_cur <= __cv_state_9_state_i2c_STOP_FALL;
                                            scl_low <= 1'b1;
                                        end
                                    end
                                end
                            end
                        end
                    end
                end
                __cv_state_9_state_i2c_STOP_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_STOP_SETUP;
                        sda_low <= 1'b1;
                    end
                end
                __cv_state_9_state_i2c_STOP_SETUP: begin
                    if (tick) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_STOP_RISE;
                        scl_low <= 1'b0;
                    end
                end
                __cv_state_9_state_i2c_STOP_RISE: begin
                    if ((tick && scl_i_sync_3)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_STOP_HIGH;
                    end
                end
                __cv_state_9_state_i2c_STOP_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_STOP_RISE;
                    end else begin
                        if (tick) begin
                            state_i2c_cur <= __cv_state_9_state_i2c_STOP_RELEASE;
                            sda_low <= 1'b0;
                        end
                    end
                end
                __cv_state_9_state_i2c_STOP_RELEASE: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_IDLE;
                    end
                end
                __cv_state_9_state_i2c_RECOVER: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_IDLE;
                    end
                end
                default: begin
                    if (bus_free) begin
                        state_i2c_cur <= __cv_state_9_state_i2c_IDLE;
                        scl_low <= 1'b0;
                        sda_low <= 1'b0;
                        error <= 1'b1;
                    end else begin
                        state_i2c_cur <= __cv_state_9_state_i2c_RECOVER;
                        scl_low <= 1'b0;
                        sda_low <= 1'b0;
                        error <= 1'b1;
                    end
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
        scl_i_sync_1 <= scl;
        scl_i_sync_2 <= scl_i_sync_1;
        scl_i_sync_3 <= scl_i_sync_2;
    end
    always @(posedge clk) begin
        sda_i_sync_1 <= sda;
        sda_i_sync_2 <= sda_i_sync_1;
        sda_i_sync_3 <= sda_i_sync_2;
    end
endmodule

`default_nettype wire
