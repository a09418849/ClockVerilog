`default_nettype none
module fifo_control(
    input wire wr_clk,
    input wire rd_clk,
    input wire rst,
    input wire wr_en,
    input wire rd_en,
    output wire full,
    output wire empty,
    output wire wr_rst_busy,
    output wire rd_rst_busy,
    output reg wr_ack,
    output reg rd_valid,
    output wire wr_take,
    output wire rd_take,
    output wire [2:0] waddr,
    output wire [2:0] raddr
);
    reg [3:0] wptr;
    reg [3:0] rptr;
    reg [3:0] wgray;
    reg [3:0] rgray;
    reg wfull;
    reg rempty;
    reg w_up;
    reg r_up;
    reg [2:0] w_start;
    reg [2:0] r_start;
    wire [3:0] wnext;
    wire [3:0] rnext;
    wire [3:0] wgray_next;
    wire [3:0] rgray_next;
    wire full_next;
    wire empty_next;
    (* ASYNC_REG = "TRUE" *) reg r_up_q_sync_1;
    (* ASYNC_REG = "TRUE" *) reg r_up_q_sync_2;
    (* ASYNC_REG = "TRUE" *) reg r_up_q_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_0_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_0_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_0_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_1_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_1_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_1_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_2_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_2_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_2_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_3_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_3_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rgray_q_3_sync_3;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_rd_clk_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_rd_clk_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_rd_clk_3;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_wr_clk_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_wr_clk_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_posedge_wr_clk_3;
    (* ASYNC_REG = "TRUE" *) reg w_up_q_sync_1;
    (* ASYNC_REG = "TRUE" *) reg w_up_q_sync_2;
    (* ASYNC_REG = "TRUE" *) reg w_up_q_sync_3;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_0_sync_1;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_0_sync_2;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_0_sync_3;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_1_sync_1;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_1_sync_2;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_1_sync_3;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_2_sync_1;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_2_sync_2;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_2_sync_3;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_3_sync_1;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_3_sync_2;
    (* ASYNC_REG = "TRUE" *) reg wgray_q_3_sync_3;
    assign wr_rst_busy = ((rst_sync_posedge_wr_clk_3 || (!w_up)) || (!r_up_q_sync_3));
    assign rd_rst_busy = ((rst_sync_posedge_rd_clk_3 || (!r_up)) || (!w_up_q_sync_3));
    assign full = (wr_rst_busy || wfull);
    assign empty = (rd_rst_busy || rempty);
    assign wr_take = (wr_en && (!full));
    assign rd_take = (rd_en && (!empty));
    assign wnext = (wptr + wr_take);
    assign rnext = (rptr + rd_take);
    assign wgray_next = (wnext ^ ((wnext >> 32'd1)));
    assign rgray_next = (rnext ^ ((rnext >> 32'd1)));
    assign full_next = (wgray_next == (({rgray_q_3_sync_3, rgray_q_2_sync_3, rgray_q_1_sync_3, rgray_q_0_sync_3} ^ 4'b1100)));
    assign empty_next = (rgray_next == {wgray_q_3_sync_3, wgray_q_2_sync_3, wgray_q_1_sync_3, wgray_q_0_sync_3});
    assign waddr = wptr[2:0];
    assign raddr = rptr[2:0];
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            w_start <= 3'd0;
        end else begin
            if ((!w_up)) begin
                if ((w_start == 3'd4)) begin
                end else begin
                    w_start <= (w_start + 3'd1);
                end
            end
        end
    end
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            w_up <= 1'b0;
        end else begin
            if ((!w_up)) begin
                if ((w_start == 3'd4)) begin
                    w_up <= 1'b1;
                end
            end
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            r_start <= 3'd0;
        end else begin
            if ((!r_up)) begin
                if ((r_start == 3'd4)) begin
                end else begin
                    r_start <= (r_start + 3'd1);
                end
            end
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            r_up <= 1'b0;
        end else begin
            if ((!r_up)) begin
                if ((r_start == 3'd4)) begin
                    r_up <= 1'b1;
                end
            end
        end
    end
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            wfull <= 1'b0;
        end else begin
            wfull <= full_next;
        end
    end
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            wgray <= 4'd0;
        end else begin
            wgray <= wgray_next;
        end
    end
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            wptr <= 4'd0;
        end else begin
            wptr <= wnext;
        end
    end
    always @(posedge wr_clk) begin
        if (rst_sync_posedge_wr_clk_3) begin
            wr_ack <= 1'b0;
        end else begin
            wr_ack <= wr_take;
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            rd_valid <= 1'b0;
        end else begin
            rd_valid <= rd_take;
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            rempty <= 1'b1;
        end else begin
            rempty <= empty_next;
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            rgray <= 4'd0;
        end else begin
            rgray <= rgray_next;
        end
    end
    always @(posedge rd_clk) begin
        if (rst_sync_posedge_rd_clk_3) begin
            rptr <= 4'd0;
        end else begin
            rptr <= rnext;
        end
    end
    always @(posedge wr_clk) begin
        r_up_q_sync_1 <= r_up;
        r_up_q_sync_2 <= r_up_q_sync_1;
        r_up_q_sync_3 <= r_up_q_sync_2;
    end
    always @(posedge wr_clk) begin
        rgray_q_0_sync_1 <= rgray[0];
        rgray_q_0_sync_2 <= rgray_q_0_sync_1;
        rgray_q_0_sync_3 <= rgray_q_0_sync_2;
    end
    always @(posedge wr_clk) begin
        rgray_q_1_sync_1 <= rgray[1];
        rgray_q_1_sync_2 <= rgray_q_1_sync_1;
        rgray_q_1_sync_3 <= rgray_q_1_sync_2;
    end
    always @(posedge wr_clk) begin
        rgray_q_2_sync_1 <= rgray[2];
        rgray_q_2_sync_2 <= rgray_q_2_sync_1;
        rgray_q_2_sync_3 <= rgray_q_2_sync_2;
    end
    always @(posedge wr_clk) begin
        rgray_q_3_sync_1 <= rgray[3];
        rgray_q_3_sync_2 <= rgray_q_3_sync_1;
        rgray_q_3_sync_3 <= rgray_q_3_sync_2;
    end
    always @(posedge rd_clk) begin
        rst_sync_posedge_rd_clk_1 <= rst;
        rst_sync_posedge_rd_clk_2 <= rst_sync_posedge_rd_clk_1;
        rst_sync_posedge_rd_clk_3 <= rst_sync_posedge_rd_clk_2;
    end
    always @(posedge wr_clk) begin
        rst_sync_posedge_wr_clk_1 <= rst;
        rst_sync_posedge_wr_clk_2 <= rst_sync_posedge_wr_clk_1;
        rst_sync_posedge_wr_clk_3 <= rst_sync_posedge_wr_clk_2;
    end
    always @(posedge rd_clk) begin
        w_up_q_sync_1 <= w_up;
        w_up_q_sync_2 <= w_up_q_sync_1;
        w_up_q_sync_3 <= w_up_q_sync_2;
    end
    always @(posedge rd_clk) begin
        wgray_q_0_sync_1 <= wgray[0];
        wgray_q_0_sync_2 <= wgray_q_0_sync_1;
        wgray_q_0_sync_3 <= wgray_q_0_sync_2;
    end
    always @(posedge rd_clk) begin
        wgray_q_1_sync_1 <= wgray[1];
        wgray_q_1_sync_2 <= wgray_q_1_sync_1;
        wgray_q_1_sync_3 <= wgray_q_1_sync_2;
    end
    always @(posedge rd_clk) begin
        wgray_q_2_sync_1 <= wgray[2];
        wgray_q_2_sync_2 <= wgray_q_2_sync_1;
        wgray_q_2_sync_3 <= wgray_q_2_sync_2;
    end
    always @(posedge rd_clk) begin
        wgray_q_3_sync_1 <= wgray[3];
        wgray_q_3_sync_2 <= wgray_q_3_sync_1;
        wgray_q_3_sync_3 <= wgray_q_3_sync_2;
    end
endmodule

module fifo_storage(
    input wire wr_clk,
    input wire rd_clk,
    input wire wr_take,
    input wire rd_take,
    input wire rd_rst_busy,
    input wire [2:0] waddr,
    input wire [2:0] raddr,
    input wire [7:0] din,
    output reg [7:0] rd_data
);
    reg [7:0] buffer_q_word_0;
    reg [7:0] buffer_q_word_1;
    reg [7:0] buffer_q_word_2;
    reg [7:0] buffer_q_word_3;
    reg [7:0] buffer_q_word_4;
    reg [7:0] buffer_q_word_5;
    reg [7:0] buffer_q_word_6;
    reg [7:0] buffer_q_word_7;
    always @(posedge wr_clk) begin
        if (wr_take) begin
            if (waddr == 3'd0) buffer_q_word_0[7:0] <= din;
            if (waddr == 3'd1) buffer_q_word_1[7:0] <= din;
            if (waddr == 3'd2) buffer_q_word_2[7:0] <= din;
            if (waddr == 3'd3) buffer_q_word_3[7:0] <= din;
            if (waddr == 3'd4) buffer_q_word_4[7:0] <= din;
            if (waddr == 3'd5) buffer_q_word_5[7:0] <= din;
            if (waddr == 3'd6) buffer_q_word_6[7:0] <= din;
            if (waddr == 3'd7) buffer_q_word_7[7:0] <= din;
        end
    end
    always @(posedge rd_clk) begin
        if (rd_rst_busy) begin
            rd_data <= 8'd0;
        end else begin
            if (rd_take) begin
                rd_data <= (((raddr & 3'd4) != 3'd0) ? (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ?
        buffer_q_word_7[7:0] : buffer_q_word_6[7:0]) : (((raddr & 3'd1) != 3'd0) ? buffer_q_word_5[7:0] : buffer_q_word_4[7:0])) :
        (((raddr & 3'd2) != 3'd0) ? (((raddr & 3'd1) != 3'd0) ? buffer_q_word_3[7:0] : buffer_q_word_2[7:0]) : (((raddr & 3'd1) !=
        3'd0) ? buffer_q_word_1[7:0] : buffer_q_word_0[7:0])));
            end
        end
    end
endmodule

module async_fifo(
    input wire wr_clk,
    input wire rd_clk,
    input wire rst,
    input wire wr_en,
    input wire rd_en,
    input wire [7:0] din,
    output wire full,
    output wire empty,
    output wire wr_rst_busy,
    output wire rd_rst_busy,
    output wire wr_ack,
    output wire rd_valid,
    output wire [7:0] rd_data
);
    wire wr_take;
    wire rd_take;
    wire [2:0] waddr;
    wire [2:0] raddr;
    fifo_control u_control (.wr_clk(wr_clk), .rd_clk(rd_clk), .rst(rst), .wr_en(wr_en), .rd_en(rd_en), .full(full),
        .empty(empty), .wr_rst_busy(wr_rst_busy), .rd_rst_busy(rd_rst_busy), .wr_ack(wr_ack), .rd_valid(rd_valid),
        .wr_take(wr_take), .rd_take(rd_take), .waddr(waddr), .raddr(raddr));
    fifo_storage u_storage (.wr_clk(wr_clk), .rd_clk(rd_clk), .wr_take(wr_take), .rd_take(rd_take),
        .rd_rst_busy(rd_rst_busy), .waddr(waddr), .raddr(raddr), .din(din), .rd_data(rd_data));
endmodule

`default_nettype wire
