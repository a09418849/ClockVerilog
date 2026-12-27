`default_nettype none
module apb_onehot(
    input wire pclk,
    input wire rst,
    input wire req_valid,
    input wire [31:0] req_addr,
    input wire req_write,
    input wire [31:0] req_wdata,
    input wire [3:0] req_strb,
    input wire PREADY,
    input wire [31:0] PRDATA,
    input wire PSLVERR,
    output wire req_ready,
    output wire PSEL,
    output wire PENABLE,
    output wire [3:0] PSTRB,
    output wire [2:0] PPROT,
    output reg [31:0] PADDR,
    output reg PWRITE,
    output reg [31:0] PWDATA,
    output reg [31:0] rdata,
    output reg error,
    output reg done
);
    reg [3:0] strb;
    localparam [2:0] __cv_state_9_state_apb_IDLE = 3'b001;
    localparam [2:0] __cv_state_9_state_apb_SETUP = 3'b010;
    localparam [2:0] __cv_state_9_state_apb_ACCESS = 3'b100;
    (* fsm_encoding = "none" *) reg [2:0] state_apb_cur;
    wire accept;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    assign PSTRB = (PWRITE ? strb : 4'b0000);
    assign PPROT = 3'b000;
    assign req_ready = (((state_apb_cur == __cv_state_9_state_apb_IDLE)) && (!rst_sync_3));
    assign accept = (req_valid && req_ready);
    assign PSEL = (((state_apb_cur == __cv_state_9_state_apb_SETUP)) || ((state_apb_cur == __cv_state_9_state_apb_ACCESS)));
    assign PENABLE = (state_apb_cur == __cv_state_9_state_apb_ACCESS);
    always @(posedge pclk) begin
        done <= ((PENABLE && PREADY) && (!rst_sync_3));
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            state_apb_cur <= __cv_state_9_state_apb_IDLE;
            PADDR <= 32'd0;
            PWRITE <= 1'b0;
            PWDATA <= 32'd0;
            strb <= 4'd0;
            rdata <= 32'd0;
            error <= 1'b0;
        end else begin
            case (state_apb_cur)
                __cv_state_9_state_apb_IDLE: begin
                    if (accept) begin
                        state_apb_cur <= __cv_state_9_state_apb_SETUP;
                        PADDR <= req_addr;
                        PWRITE <= req_write;
                        PWDATA <= req_wdata;
                        strb <= req_strb;
                    end
                end
                __cv_state_9_state_apb_SETUP: begin
                    state_apb_cur <= __cv_state_9_state_apb_ACCESS;
                end
                __cv_state_9_state_apb_ACCESS: begin
                    if (PREADY) begin
                        state_apb_cur <= __cv_state_9_state_apb_IDLE;
                        error <= PSLVERR;
                        if ((!PWRITE)) begin
                            rdata <= PRDATA;
                        end
                    end
                end
                default: begin
                    state_apb_cur <= __cv_state_9_state_apb_IDLE;
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
endmodule

`default_nettype wire
