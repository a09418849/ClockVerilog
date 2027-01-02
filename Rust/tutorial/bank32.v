`default_nettype none
module bank32(
    input wire clk,
    input wire rst,
    input wire we,
    input wire [4:0] addr,
    input wire [31:0] data,
    output wire [31:0] value
);
    reg [31:0] rf_q_word_0;
    reg [31:0] rf_q_word_1;
    reg [31:0] rf_q_word_2;
    reg [31:0] rf_q_word_3;
    reg [31:0] rf_q_word_4;
    reg [31:0] rf_q_word_5;
    reg [31:0] rf_q_word_6;
    reg [31:0] rf_q_word_7;
    reg [31:0] rf_q_word_8;
    reg [31:0] rf_q_word_9;
    reg [31:0] rf_q_word_10;
    reg [31:0] rf_q_word_11;
    reg [31:0] rf_q_word_12;
    reg [31:0] rf_q_word_13;
    reg [31:0] rf_q_word_14;
    reg [31:0] rf_q_word_15;
    reg [31:0] rf_q_word_16;
    reg [31:0] rf_q_word_17;
    reg [31:0] rf_q_word_18;
    reg [31:0] rf_q_word_19;
    reg [31:0] rf_q_word_20;
    reg [31:0] rf_q_word_21;
    reg [31:0] rf_q_word_22;
    reg [31:0] rf_q_word_23;
    reg [31:0] rf_q_word_24;
    reg [31:0] rf_q_word_25;
    reg [31:0] rf_q_word_26;
    reg [31:0] rf_q_word_27;
    reg [31:0] rf_q_word_28;
    reg [31:0] rf_q_word_29;
    reg [31:0] rf_q_word_30;
    reg [31:0] rf_q_word_31;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_1;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_2;
    (* ASYNC_REG = "TRUE" *) reg rst_sync_3;
    assign value = (((addr & 5'd16) != 5'd0) ? (((addr & 5'd8) != 5'd0) ? (((addr & 5'd4) != 5'd0) ? (((addr & 5'd2) !=
        5'd0) ? (((addr & 5'd1) != 5'd0) ? rf_q_word_31[31:0] : rf_q_word_30[31:0]) : (((addr & 5'd1) != 5'd0) ? rf_q_word_29[31:0]
        : rf_q_word_28[31:0])) : (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ? rf_q_word_27[31:0] : rf_q_word_26[31:0]) :
        (((addr & 5'd1) != 5'd0) ? rf_q_word_25[31:0] : rf_q_word_24[31:0]))) : (((addr & 5'd4) != 5'd0) ? (((addr & 5'd2) != 5'd0)
        ? (((addr & 5'd1) != 5'd0) ? rf_q_word_23[31:0] : rf_q_word_22[31:0]) : (((addr & 5'd1) != 5'd0) ? rf_q_word_21[31:0] :
        rf_q_word_20[31:0])) : (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ? rf_q_word_19[31:0] : rf_q_word_18[31:0]) :
        (((addr & 5'd1) != 5'd0) ? rf_q_word_17[31:0] : rf_q_word_16[31:0])))) : (((addr & 5'd8) != 5'd0) ? (((addr & 5'd4) !=
        5'd0) ? (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ? rf_q_word_15[31:0] : rf_q_word_14[31:0]) : (((addr & 5'd1) !=
        5'd0) ? rf_q_word_13[31:0] : rf_q_word_12[31:0])) : (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ?
        rf_q_word_11[31:0] : rf_q_word_10[31:0]) : (((addr & 5'd1) != 5'd0) ? rf_q_word_9[31:0] : rf_q_word_8[31:0]))) : (((addr &
        5'd4) != 5'd0) ? (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ? rf_q_word_7[31:0] : rf_q_word_6[31:0]) : (((addr &
        5'd1) != 5'd0) ? rf_q_word_5[31:0] : rf_q_word_4[31:0])) : (((addr & 5'd2) != 5'd0) ? (((addr & 5'd1) != 5'd0) ?
        rf_q_word_3[31:0] : rf_q_word_2[31:0]) : (((addr & 5'd1) != 5'd0) ? rf_q_word_1[31:0] : rf_q_word_0[31:0])))));
    always @(posedge clk) begin
        if (rst_sync_3) begin
            rf_q_word_0[31:0] <= 32'd0;
            rf_q_word_1[31:0] <= 32'd0;
            rf_q_word_2[31:0] <= 32'd0;
            rf_q_word_3[31:0] <= 32'd0;
            rf_q_word_4[31:0] <= 32'd0;
            rf_q_word_5[31:0] <= 32'd0;
            rf_q_word_6[31:0] <= 32'd0;
            rf_q_word_7[31:0] <= 32'd0;
            rf_q_word_8[31:0] <= 32'd0;
            rf_q_word_9[31:0] <= 32'd0;
            rf_q_word_10[31:0] <= 32'd0;
            rf_q_word_11[31:0] <= 32'd0;
            rf_q_word_12[31:0] <= 32'd0;
            rf_q_word_13[31:0] <= 32'd0;
            rf_q_word_14[31:0] <= 32'd0;
            rf_q_word_15[31:0] <= 32'd0;
            rf_q_word_16[31:0] <= 32'd0;
            rf_q_word_17[31:0] <= 32'd0;
            rf_q_word_18[31:0] <= 32'd0;
            rf_q_word_19[31:0] <= 32'd0;
            rf_q_word_20[31:0] <= 32'd0;
            rf_q_word_21[31:0] <= 32'd0;
            rf_q_word_22[31:0] <= 32'd0;
            rf_q_word_23[31:0] <= 32'd0;
            rf_q_word_24[31:0] <= 32'd0;
            rf_q_word_25[31:0] <= 32'd0;
            rf_q_word_26[31:0] <= 32'd0;
            rf_q_word_27[31:0] <= 32'd0;
            rf_q_word_28[31:0] <= 32'd0;
            rf_q_word_29[31:0] <= 32'd0;
            rf_q_word_30[31:0] <= 32'd0;
            rf_q_word_31[31:0] <= 32'd0;
        end else begin
            if (we) begin
                if (addr == 5'd0) rf_q_word_0[31:0] <= data;
                if (addr == 5'd1) rf_q_word_1[31:0] <= data;
                if (addr == 5'd2) rf_q_word_2[31:0] <= data;
                if (addr == 5'd3) rf_q_word_3[31:0] <= data;
                if (addr == 5'd4) rf_q_word_4[31:0] <= data;
                if (addr == 5'd5) rf_q_word_5[31:0] <= data;
                if (addr == 5'd6) rf_q_word_6[31:0] <= data;
                if (addr == 5'd7) rf_q_word_7[31:0] <= data;
                if (addr == 5'd8) rf_q_word_8[31:0] <= data;
                if (addr == 5'd9) rf_q_word_9[31:0] <= data;
                if (addr == 5'd10) rf_q_word_10[31:0] <= data;
                if (addr == 5'd11) rf_q_word_11[31:0] <= data;
                if (addr == 5'd12) rf_q_word_12[31:0] <= data;
                if (addr == 5'd13) rf_q_word_13[31:0] <= data;
                if (addr == 5'd14) rf_q_word_14[31:0] <= data;
                if (addr == 5'd15) rf_q_word_15[31:0] <= data;
                if (addr == 5'd16) rf_q_word_16[31:0] <= data;
                if (addr == 5'd17) rf_q_word_17[31:0] <= data;
                if (addr == 5'd18) rf_q_word_18[31:0] <= data;
                if (addr == 5'd19) rf_q_word_19[31:0] <= data;
                if (addr == 5'd20) rf_q_word_20[31:0] <= data;
                if (addr == 5'd21) rf_q_word_21[31:0] <= data;
                if (addr == 5'd22) rf_q_word_22[31:0] <= data;
                if (addr == 5'd23) rf_q_word_23[31:0] <= data;
                if (addr == 5'd24) rf_q_word_24[31:0] <= data;
                if (addr == 5'd25) rf_q_word_25[31:0] <= data;
                if (addr == 5'd26) rf_q_word_26[31:0] <= data;
                if (addr == 5'd27) rf_q_word_27[31:0] <= data;
                if (addr == 5'd28) rf_q_word_28[31:0] <= data;
                if (addr == 5'd29) rf_q_word_29[31:0] <= data;
                if (addr == 5'd30) rf_q_word_30[31:0] <= data;
                if (addr == 5'd31) rf_q_word_31[31:0] <= data;
            end
        end
    end
    always @(posedge clk) begin
        rst_sync_1 <= rst;
        rst_sync_2 <= rst_sync_1;
        rst_sync_3 <= rst_sync_2;
    end
endmodule

`default_nettype wire
