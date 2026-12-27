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
    localparam [3:0] IDLE = 4'b0000;
    localparam [3:0] WAIT_FREE = 4'b0001;
    localparam [3:0] FREE_HOLD = 4'b0010;
    localparam [3:0] START_HOLD = 4'b0011;
    localparam [3:0] BIT_FALL = 4'b0100;
    localparam [3:0] BIT_SETUP = 4'b0101;
    localparam [3:0] BIT_RISE = 4'b0110;
    localparam [3:0] BIT_HIGH = 4'b0111;
    localparam [3:0] STOP_FALL = 4'b1000;
    localparam [3:0] STOP_SETUP = 4'b1001;
    localparam [3:0] STOP_RISE = 4'b1010;
    localparam [3:0] STOP_HIGH = 4'b1011;
    localparam [3:0] STOP_RELEASE = 4'b1100;
    localparam [3:0] RECOVER = 4'b1101;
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
    assign req_ready = (((state_i2c_cur == IDLE)) && (!rst_sync_3));
    assign accept = (req_valid && req_ready);
    assign busy = (state_i2c_cur != IDLE);
    assign bus_free = (scl_i_sync_3 && sda_i_sync_3);
    assign sending = (((phase != PH_RX)) && ((slot != 4'd8)));
    always @(posedge clk) begin
        div <= (rst_sync_3 ? DIV_ZERO : ((tick ? DIV_ZERO : (div + DIV_ONE))));
    end
    always @(posedge clk) begin
        done <= (((tick && ((state_i2c_cur == STOP_RELEASE))) && bus_free) && (!rst_sync_3));
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            state_i2c_cur <= IDLE;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        state_i2c_cur <= WAIT_FREE;
                    end
                end
                WAIT_FREE: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= FREE_HOLD;
                    end
                end
                FREE_HOLD: begin
                    if ((!bus_free)) begin
                        state_i2c_cur <= WAIT_FREE;
                    end else begin
                        if (tick) begin
                            state_i2c_cur <= START_HOLD;
                        end
                    end
                end
                START_HOLD: begin
                    if (tick) begin
                        state_i2c_cur <= BIT_FALL;
                    end
                end
                BIT_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= BIT_SETUP;
                    end
                end
                BIT_SETUP: begin
                    if (tick) begin
                        state_i2c_cur <= BIT_RISE;
                    end
                end
                BIT_RISE: begin
                    if ((tick && scl_i_sync_3)) begin
                        state_i2c_cur <= BIT_HIGH;
                    end
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= BIT_RISE;
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            state_i2c_cur <= BIT_FALL;
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                                state_i2c_cur <= STOP_FALL;
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                    state_i2c_cur <= STOP_FALL;
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        state_i2c_cur <= BIT_FALL;
                                    end else begin
                                        if (tick) begin
                                            state_i2c_cur <= STOP_FALL;
                                        end
                                    end
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= STOP_SETUP;
                    end
                end
                STOP_SETUP: begin
                    if (tick) begin
                        state_i2c_cur <= STOP_RISE;
                    end
                end
                STOP_RISE: begin
                    if ((tick && scl_i_sync_3)) begin
                        state_i2c_cur <= STOP_HIGH;
                    end
                end
                STOP_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        state_i2c_cur <= STOP_RISE;
                    end else begin
                        if (tick) begin
                            state_i2c_cur <= STOP_RELEASE;
                        end
                    end
                end
                STOP_RELEASE: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= IDLE;
                    end
                end
                RECOVER: begin
                    if ((tick && bus_free)) begin
                        state_i2c_cur <= IDLE;
                    end
                end
                default: begin
                    if (bus_free) begin
                        state_i2c_cur <= IDLE;
                    end else begin
                        state_i2c_cur <= RECOVER;
                    end
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            error <= 1'b0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        error <= 1'b0;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                    error <= 1'b1;
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                    if (bus_free) begin
                        error <= 1'b1;
                    end else begin
                        error <= 1'b1;
                    end
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            phase <= PH_ADDR;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        phase <= PH_ADDR;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        if (read_req) begin
                                            phase <= PH_RX;
                                        end else begin
                                            phase <= PH_TX;
                                        end
                                    end
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            read_req <= 1'b0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        read_req <= req_read;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            rx <= 8'd0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        rx <= 8'd0;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            if ((phase == PH_RX)) begin
                                rx <= {rx[6:0], sda_i_sync_3};
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            saved_wdata <= 8'd0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        saved_wdata <= req_wdata;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            scl_low <= 1'b0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        scl_low <= 1'b0;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                    if (tick) begin
                        scl_low <= 1'b1;
                    end
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                    if (tick) begin
                        scl_low <= 1'b0;
                    end
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            scl_low <= 1'b1;
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                                scl_low <= 1'b1;
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                    scl_low <= 1'b1;
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        scl_low <= 1'b1;
                                    end else begin
                                        if (tick) begin
                                            scl_low <= 1'b1;
                                        end
                                    end
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                    if (tick) begin
                        scl_low <= 1'b0;
                    end
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                    if (bus_free) begin
                        scl_low <= 1'b0;
                    end else begin
                        scl_low <= 1'b0;
                    end
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            sda_low <= 1'b0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        sda_low <= 1'b0;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                    if ((!bus_free)) begin
                    end else begin
                        if (tick) begin
                            sda_low <= 1'b1;
                        end
                    end
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        sda_low <= (sending ? (!tx[7]) : 1'b0);
                    end
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                end
                STOP_FALL: begin
                    if ((tick && (!scl_i_sync_3))) begin
                        sda_low <= 1'b1;
                    end
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if (tick) begin
                            sda_low <= 1'b0;
                        end
                    end
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                    if (bus_free) begin
                        sda_low <= 1'b0;
                    end else begin
                        sda_low <= 1'b0;
                    end
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            slot <= 4'd0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        slot <= 4'd0;
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            slot <= (slot + 4'd1);
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        slot <= 4'd0;
                                    end
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            tx <= 8'd0;
        end else begin
            case (state_i2c_cur)
                IDLE: begin
                    if (accept) begin
                        tx <= {req_addr, req_read};
                    end
                end
                WAIT_FREE: begin
                end
                FREE_HOLD: begin
                end
                START_HOLD: begin
                end
                BIT_FALL: begin
                end
                BIT_SETUP: begin
                end
                BIT_RISE: begin
                end
                BIT_HIGH: begin
                    if ((tick && (!scl_i_sync_3))) begin
                    end else begin
                        if ((tick && (slot != 4'd8))) begin
                            if ((phase == PH_RX)) begin
                            end else begin
                                tx <= {tx[6:0], 1'b0};
                            end
                        end else begin
                            if ((tick && (phase == PH_RX))) begin
                            end else begin
                                if ((tick && sda_i_sync_3)) begin
                                end else begin
                                    if ((tick && (phase == PH_ADDR))) begin
                                        if (read_req) begin
                                        end else begin
                                            tx <= saved_wdata;
                                        end
                                    end
                                end
                            end
                        end
                    end
                end
                STOP_FALL: begin
                end
                STOP_SETUP: begin
                end
                STOP_RISE: begin
                end
                STOP_HIGH: begin
                end
                STOP_RELEASE: begin
                end
                RECOVER: begin
                end
                default: begin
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
