`default_nettype none
module apb_master(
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
    localparam [1:0] IDLE = 2'd0;
    localparam [1:0] SETUP = 2'd1;
    localparam [1:0] ACCESS = 2'd2;
    (* fsm_encoding = "none" *) reg [1:0] state_apb_cur;
    wire accept;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    
    assign PSTRB = (PWRITE ? strb : 4'b0000);
    assign PPROT = 3'b000;
    assign req_ready = (((state_apb_cur == IDLE)) && (!rst_sync_3));
    assign accept = (req_valid && req_ready);
    assign PSEL = (((state_apb_cur == SETUP)) || ((state_apb_cur == ACCESS)));
    assign PENABLE = (state_apb_cur == ACCESS);
    
    always @(posedge pclk) begin
        done <= ((PENABLE && PREADY) && (!rst_sync_3));
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            PADDR <= 32'd0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                    if (accept) begin
                        PADDR <= req_addr;
                    end
                end
                SETUP: begin
                end
                ACCESS: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            PWDATA <= 32'd0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                    if (accept) begin
                        PWDATA <= req_wdata;
                    end
                end
                SETUP: begin
                end
                ACCESS: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            PWRITE <= 1'b0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                    if (accept) begin
                        PWRITE <= req_write;
                    end
                end
                SETUP: begin
                end
                ACCESS: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            error <= 1'b0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                end
                SETUP: begin
                end
                ACCESS: begin
                    if (PREADY) begin
                        error <= PSLVERR;
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            rdata <= 32'd0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                end
                SETUP: begin
                end
                ACCESS: begin
                    if (PREADY) begin
                        if ((!PWRITE)) begin
                            rdata <= PRDATA;
                        end
                    end
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            strb <= 4'd0;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                    if (accept) begin
                        strb <= req_strb;
                    end
                end
                SETUP: begin
                end
                ACCESS: begin
                end
                default: begin
                end
            endcase
        end
    end
    always @(posedge pclk) begin
        if (rst_sync_3) begin
            state_apb_cur <= IDLE;
        end else begin
            case (state_apb_cur)
                IDLE: begin
                    if (accept) begin
                        state_apb_cur <= SETUP;
                    end
                end
                SETUP: begin
                    state_apb_cur <= ACCESS;
                end
                ACCESS: begin
                    if (PREADY) begin
                        state_apb_cur <= IDLE;
                    end
                end
                default: begin
                    state_apb_cur <= IDLE;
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
