`default_nettype none
module onehot_controller(
    input wire clk,
    input wire rst,
    input wire start,
    input wire finish,
    input wire cancel,
    input wire consume,
    input wire [7:0] data,
    output wire ready,
    output wire busy,
    output wire valid,
    output reg [7:0] result
);
    localparam [3:0] IDLE = 4'b0001;
    localparam [3:0] WAITING = 4'b0010;
    localparam [3:0] REPORT = 4'b0100;
    localparam [3:0] DRAIN = 4'b1000;
    (* fsm_encoding = "none" *) reg [3:0] ctrl_cur;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    assign ready = (((ctrl_cur == IDLE)) && (!rst_sync_3));
    assign busy = (((ctrl_cur == WAITING)) && (!rst_sync_3));
    assign valid = (((ctrl_cur == REPORT)) && (!rst_sync_3));
    always @(posedge clk) begin
        if (rst_sync_3) begin
            ctrl_cur <= IDLE;
        end else begin
            case (ctrl_cur)
                IDLE: begin
                    if (start) begin
                        ctrl_cur <= WAITING;
                    end
                end
                WAITING: begin
                    if (cancel) begin
                        ctrl_cur <= DRAIN;
                    end else begin
                        if (finish) begin
                            ctrl_cur <= REPORT;
                        end
                    end
                end
                REPORT: begin
                    if (consume) begin
                        ctrl_cur <= DRAIN;
                    end
                end
                DRAIN: begin
                    ctrl_cur <= IDLE;
                end
                default: begin
                    ctrl_cur <= IDLE;
                end
            endcase
        end
    end
    always @(posedge clk) begin
        if (rst_sync_3) begin
            result <= 8'd0;
        end else begin
            case (ctrl_cur)
                IDLE: begin
                    if (start) begin
                        result <= data;
                    end
                end
                WAITING: begin
                    if (cancel) begin
                    end else begin
                        if (finish) begin
                            result <= (result + data);
                        end
                    end
                end
                REPORT: begin
                end
                DRAIN: begin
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
endmodule

`default_nettype wire
