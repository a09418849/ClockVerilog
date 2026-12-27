`default_nettype none
module pipeline(
    input wire clk,
    input wire [31:0] a,
    input wire [31:0] c,
    input wire [31:0] d,
    input wire [31:0] offset,
    output reg [31:0] y1,
    output reg [31:0] y2
);
    reg [31:0] pip_a_d_stage_1_0;
    reg [31:0] pip_c_d_stage_1_1;
    reg [31:0] pip_offset_stage_1_2;
    reg [31:0] pip_a_d_stage_1_3;
    reg [31:0] pip_c_d_stage_1_4;
    reg [31:0] pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5;
    reg [31:0] pip_offset_stage_1_6;
    reg [31:0] pip_pip_offset_stage_1_6_stage_2_7;
    always @(posedge clk) begin
        pip_a_d_stage_1_0 <= (a * d);
    end
    always @(posedge clk) begin
        pip_c_d_stage_1_1 <= (c * d);
    end
    always @(posedge clk) begin
        pip_offset_stage_1_2 <= offset;
    end
    always @(posedge clk) begin
        y1 <= ((pip_a_d_stage_1_0 + pip_c_d_stage_1_1) + pip_offset_stage_1_2);
    end
    always @(posedge clk) begin
        pip_a_d_stage_1_3 <= (a * d);
    end
    always @(posedge clk) begin
        pip_c_d_stage_1_4 <= (c * d);
    end
    always @(posedge clk) begin
        pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 <= (pip_a_d_stage_1_3 + pip_c_d_stage_1_4);
    end
    always @(posedge clk) begin
        pip_offset_stage_1_6 <= offset;
    end
    always @(posedge clk) begin
        pip_pip_offset_stage_1_6_stage_2_7 <= pip_offset_stage_1_6;
    end
    always @(posedge clk) begin
        y2 <= (pip_pip_a_d_stage_1_3_pip_c_d_stage_1_4_stage_2_5 + pip_pip_offset_stage_1_6_stage_2_7);
    end
endmodule

`default_nettype wire
